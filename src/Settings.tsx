import { useEffect, useState } from "react";
import { api } from "./api";
import ModelPicker from "./ModelPicker";
import ApmSettings from "./ApmSettings";
import MicSettings from "./MicSettings";
import SttSettings from "./SttSettings";
import Tabs from "./Tabs";
import type { TFn } from "./i18n";
import type {
  AiConfig,
  AiModel,
  ApmConfig,
  CloseBehavior,
  Config,
  DepsStatus,
  FlagDef,
  Language,
  MicConfig,
  SttConfig,
} from "./types";
const CODE_TO_TOKEN: Record<string, string> = {
  Escape: "Escape",
  Space: "Space",
  Enter: "Enter",
  Tab: "Tab",
  Backspace: "Backspace",
  Minus: "Minus",
  Equal: "Equal",
  Comma: "Comma",
  Period: "Period",
  Slash: "Slash",
  Backquote: "Grave",
};
const MODIFIER_CODES = new Set([
  "ControlLeft", "ControlRight", "AltLeft", "AltRight",
  "ShiftLeft", "ShiftRight", "MetaLeft", "MetaRight",
  "SuperLeft", "SuperRight",
]);
export function comboFromEvent(e: KeyboardEvent): string | null {
  if (MODIFIER_CODES.has(e.code)) return null;
  const parts: string[] = [];
  if (e.ctrlKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  if (e.metaKey) parts.push("Super");
  let base: string | null = null;
  if (/^Key[A-Z]$/.test(e.code)) base = e.code.slice(3);
  else if (/^Digit[0-9]$/.test(e.code)) base = e.code.slice(5);
  else if (/^F\d{1,2}$/.test(e.code)) base = e.code;
  else base = CODE_TO_TOKEN[e.code] ?? null;
  if (!base) return null;
  parts.push(base);
  return parts.join("+");
}
interface Props {
  t: TFn;
  config: Config;
  onClose: () => void;
  onSaved: (saved: Config) => void;
}
export default function Settings({ t, config, onClose, onSaved }: Props) {
  const [draft, setDraft] = useState<Config>(() => JSON.parse(JSON.stringify(config)));
  const [tab, setTab] = useState<"general" | "flags" | "apm" | "voice" | "dynamic" | "timeline" | "ai">("general");
  const [deps, setDeps] = useState<DepsStatus | null>(null);
  const [depsBusy, setDepsBusy] = useState(false);
  const [depsInstalled, setDepsInstalled] = useState<string | null>(null);
  const [depsError, setDepsError] = useState<string | null>(null);
  const [capturing, setCapturing] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [aiResult, setAiResult] = useState<string | null>(null);
  const [aiHint, setAiHint] = useState<string | null>(null);
  const [aiModels, setAiModels] = useState<AiModel[]>([]);
  const [lastSaved, setLastSaved] = useState(() => JSON.stringify(config));
  const dirty = JSON.stringify(draft) !== lastSaved;
  useEffect(() => {
    const root = document.documentElement;
    for (const [key, value] of Object.entries(draft.timeline)) {
      if (key.startsWith("color_")) root.style.setProperty(`--track-${key.slice(6)}`, value);
    }
  }, [draft.timeline]);
  const aiProvider = draft.ai.provider;
  const showAiKey = aiProvider === "openai" || aiProvider === "claude" || aiProvider === "openrouter" || aiProvider === "custom";
  const showAiBaseUrl = aiProvider === "ollama" || aiProvider === "custom";
  const showTranscribe = aiProvider === "openai" || aiProvider === "custom";
  const loadAiModels = () => {
    setAiHint(null);
    api
      .aiModels(draft.ai)
      .then((models) => {
        setAiModels(models);
        setAiHint(t("settings.ai_models_loaded", String(models.length)));
      })
      .catch((e) => setAiHint(String(e)));
  };
  const checkAi = () => {
    setAiResult(null);
    api
      .aiCheck(draft.ai)
      .then((m) => setAiResult(t("settings.ai_check_ok", m)))
      .catch((e) => setAiResult(String(e)));
  };
  useEffect(() => {
    if (!capturing) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.code === "Escape") {
        setCapturing(null);
        return;
      }
      const combo = comboFromEvent(e);
      if (!combo) return;
      setDraft((d) => ({
        ...d,
        flags: d.flags.map((f) => (f.id === capturing ? { ...f, hotkey: combo } : f)),
      }));
      setCapturing(null);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [capturing]);
  useEffect(() => {
    api.depsStatus().then(setDeps).catch(() => {});
  }, []);
  const installDeps = async () => {
    setDepsBusy(true);
    setDepsError(null);
    try {
      const path = await api.installFfmpeg();
      setDepsInstalled(path);
      const fresh = await api.depsStatus().catch(() => null);
      if (fresh) setDeps(fresh);
    } catch (e) {
      setDepsError(String(e));
    } finally {
      setDepsBusy(false);
    }
  };
  const patchFlag = (id: string, update: Partial<FlagDef>) =>
    setDraft((d) => ({
      ...d,
      flags: d.flags.map((f) => (f.id === id ? { ...f, ...update } : f)),
    }));
  const addFlag = () =>
    setDraft((d) => ({
      ...d,
      flags: [
        ...d.flags,
        {
          id: `flag_${Date.now().toString(36)}`,
          name: t("settings.new_flag"),
          emoji: "⭐",
          hotkey: "",
        },
      ],
    }));
  const importFlags = async () => {
    try {
      const set = await api.importFlags();
      if (set) setDraft((d) => ({ ...d, flags: set.flags }));
    } catch (e) {
      setError(String(e));
    }
  };
  const exportFlags = async () => {
    try {
      await api.exportFlags(draft.flags);
    } catch (e) {
      setError(String(e));
    }
  };
  const save = async () => {
    const ids = new Set<string>();
    for (const f of draft.flags) {
      if (!/^[a-z0-9_-]+$/.test(f.id)) {
        setError(t("settings.err_bad_id", f.id));
        return;
      }
      if (ids.has(f.id)) {
        setError(t("settings.err_dup_id", f.id));
        return;
      }
      ids.add(f.id);
    }
    const hotkeys = draft.flags.map((f) => f.hotkey.trim().toLowerCase()).filter(Boolean);
    if (new Set(hotkeys).size !== hotkeys.length) {
      setError(t("settings.err_hotkey_conflict"));
      return;
    }
    try {
      await api.saveConfig(draft);
      setLastSaved(JSON.stringify(draft));
      onSaved(draft);
    } catch (e) {
      setError(String(e));
    }
  };
  return (
    <div className="modal-backdrop">
      <div className="modal" data-fill onClick={(e) => e.stopPropagation()}>
        <h2>{t("settings.title")}</h2>
        <button className="modal-close" title={t("settings.close")} onClick={() => onClose()}>
          ✕
        </button>
        <Tabs
          tabs={[
            { id: "general", label: t("settings.tab_general") },
            { id: "flags", label: t("settings.tab_flags") },
            { id: "apm", label: t("settings.tab_apm") },
            { id: "voice", label: t("settings.tab_voice") },
            { id: "dynamic", label: t("settings.tab_dynamic") },
            { id: "timeline", label: t("settings.tab_timeline") },
            { id: "ai", label: t("settings.tab_ai") },
          ]}
          active={tab}
          onSelect={(id) => setTab(id as typeof tab)}
        />
        <div className="modal-body">
        {tab === "general" && (
          <>
            <section>
              <h3>{t("settings.obs")}</h3>
              <div className="form-row">
                <label>
                  {t("settings.host")}
                  <input
                    value={draft.obs.host}
                    onChange={(e) => setDraft((d) => ({ ...d, obs: { ...d.obs, host: e.target.value } }))}
                  />
                </label>
                <label>
                  {t("settings.port")}
                  <input
                    type="number"
                    value={draft.obs.port}
                    onChange={(e) =>
                      setDraft((d) => ({ ...d, obs: { ...d.obs, port: Number(e.target.value) || 4455 } }))
                    }
                  />
                </label>
                <label>
                  {t("settings.password")}
                  <input
                    type="password"
                    value={draft.obs.password}
                    onChange={(e) => setDraft((d) => ({ ...d, obs: { ...d.obs, password: e.target.value } }))}
                  />
                </label>
              </div>
            </section>
            <section>
              <h3>{t("settings.export")}</h3>
              <div className="form-col">
                <label className="field">
                  <span className="field-label">{t("settings.export_dir")}</span>
                  <div className="row">
                    <input
                      value={draft.export.dir}
                      placeholder={t("settings.export_dir_placeholder")}
                      onChange={(e) => setDraft((d) => ({ ...d, export: { ...d.export, dir: e.target.value } }))}
                    />
                    <button
                      type="button"
                      onClick={() =>
                        void api.pickFolder().then((p) => {
                          if (p) setDraft((d) => ({ ...d, export: { ...d.export, dir: p } }));
                        })
                      }
                    >
                      {t("settings.choose")}
                    </button>
                    <button
                      type="button"
                      disabled={!draft.export.dir}
                      onClick={() => setDraft((d) => ({ ...d, export: { ...d.export, dir: "" } }))}
                    >
                      {t("settings.reset")}
                    </button>
                  </div>
                  <span className="dim">{t("settings.export_dir_hint")}</span>
                </label>
                <div className="field-row">
                  <label className="field">
                    <span className="field-label">{t("settings.container")}</span>
                    <select
                      value={draft.export.container}
                      onChange={(e) =>
                        setDraft((d) => ({
                          ...d,
                          export: { ...d.export, container: e.target.value as "mp4" | "mkv" },
                        }))
                      }
                    >
                      <option value="mp4">mp4</option>
                      <option value="mkv">mkv</option>
                    </select>
                    <span className="dim">{t("settings.container_hint")}</span>
                  </label>
                  <label className="field">
                    <span className="field-label">{t("settings.codec")}</span>
                    <select
                      value={draft.export.codec}
                      disabled={draft.export.fast_copy}
                      onChange={(e) =>
                        setDraft((d) => ({ ...d, export: { ...d.export, codec: e.target.value as "h264" | "h265" } }))
                      }
                    >
                      <option value="h264">h264</option>
                      <option value="h265">h265</option>
                    </select>
                    <span className="dim">{t("settings.codec_hint")}</span>
                  </label>
                </div>
                <label className="field">
                  <span className="field-label">{t("settings.quality", draft.export.quality)}</span>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    value={draft.export.quality}
                    disabled={draft.export.fast_copy}
                    onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        export: { ...d.export, quality: Number(e.target.value) },
                      }))
                    }
                  />
                  <span className="dim">
                    {draft.export.fast_copy ? t("settings.quality_unused") : t("settings.quality_hint")}
                  </span>
                </label>
                <label className="field checkbox-field">
                  <input
                    type="checkbox"
                    checked={draft.export.fast_copy}
                    onChange={(e) =>
                      setDraft((d) => ({ ...d, export: { ...d.export, fast_copy: e.target.checked } }))
                    }
                  />
                  <span className="field-label">{t("settings.fast_copy")}</span>
                  <span className="dim">{t("settings.fast_copy_hint")}</span>
                </label>
              </div>
            </section>
            <section>
              <h3>{t("settings.window")}</h3>
              <div className="form-row">
                <label>
                  {t("settings.close_behavior")}
                  <select
                    value={draft.window.close_behavior}
                    onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        window: {
                          ...d.window,
                          close_behavior: e.target.value as CloseBehavior,
                        },
                      }))
                    }
                  >
                    <option value="hide_to_tray">{t("settings.close_hide")}</option>
                    <option value="close">{t("settings.close_quit")}</option>
                  </select>
                </label>
                <span className="dim">{t("settings.close_hint")}</span>
              </div>
            </section>
            <section>
              <h3>{t("settings.language")}</h3>
              <div className="form-row">
                <select
                  value={draft.ui.language}
                  onChange={(e) =>
                    setDraft((d) => ({ ...d, ui: { ...d.ui, language: e.target.value as Language } }))
                  }
                >
                  <option value="en">English</option>
                  <option value="ru">Русский</option>
                </select>
              </div>
            </section>
            <section>
              <h3>{t("data.title")}</h3>
              <div className="form-row">
                <label>
                  {t("data.dir")}
                  <div className="field-row">
                    <input
                      value={draft.data.dir}
                      placeholder={t("data.dir_placeholder")}
                      onChange={(e) =>
                        setDraft((d) => ({ ...d, data: { ...d.data, dir: e.target.value } }))
                      }
                    />
                    <button
                      type="button"
                      onClick={() =>
                        void api.pickFolder().then((p) => {
                          if (p) setDraft((d) => ({ ...d, data: { ...d.data, dir: p } }));
                        })
                      }
                    >
                      {t("settings.choose")}
                    </button>
                    <button
                      type="button"
                      disabled={!draft.data.dir}
                      onClick={() => setDraft((d) => ({ ...d, data: { ...d.data, dir: "" } }))}
                    >
                      {t("settings.reset")}
                    </button>
                  </div>
                  <span className="dim">{t("data.dir_hint")}</span>
                </label>
              </div>
              <div className="form-row">
                <label>
                  <input
                    type="checkbox"
                    checked={draft.data.same_as_records}
                    onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        data: { ...d.data, same_as_records: e.target.checked },
                      }))
                    }
                  />
                  {t("data.same_as_records")}
                </label>
                <span className="dim">{t("data.same_as_records_hint")}</span>
              </div>
            </section>
            <section>
              <h3>{t("deps.title")}</h3>
              <div className="form-row">
                {deps?.ffmpeg ? (
                  <span className="ok">{t("help.ffmpeg_found", deps.ffmpeg_path ?? "")}</span>
                ) : (
                  <>
                    <span className="bad">{t("help.ffmpeg_missing")}</span>
                    <button type="button" disabled={depsBusy} onClick={() => void installDeps()}>
                      {depsBusy ? t("help.installing") : t("deps.install_ffmpeg")}
                    </button>
                    {depsInstalled && (
                      <span className="ok">{t("help.installed", depsInstalled)}</span>
                    )}
                  </>
                )}
              </div>
              {depsError && <div className="bad">{t("help.install_failed", depsError)}</div>}
            </section>
          </>
        )}
        {tab === "ai" && (
          <section>
            <h3>{t("settings.ai")}</h3>
            <div className="form-row">
              <label>
                {t("settings.ai_provider")}
                <select
                  value={draft.ai.provider}
                  onChange={(e) => {
                    const provider = e.target.value as AiConfig["provider"];
                    const base_url =
                      provider === "ollama" && !draft.ai.base_url
                        ? "http://localhost:11434"
                        : draft.ai.base_url;
                    setDraft({ ...draft, ai: { ...draft.ai, provider, base_url } });
                    setAiModels([]);
                    setAiHint(null);
                  }}
                >
                  <option value="none">{t("settings.ai_provider_none")}</option>
                  <option value="openai">OpenAI</option>
                  <option value="claude">Claude</option>
                  <option value="openrouter">OpenRouter</option>
                  <option value="ollama">Ollama</option>
                  <option value="custom">{t("settings.ai_provider_custom")}</option>
                </select>
              </label>
            </div>
            {showAiKey && (
              <div className="form-row">
                <label>
                  {t("settings.ai_api_key")}
                  <input
                    type="password"
                    value={draft.ai.api_key}
                    onChange={(e) => setDraft({ ...draft, ai: { ...draft.ai, api_key: e.target.value } })}
                  />
                </label>
              </div>
            )}
            {showAiBaseUrl && (
              <div className="form-row">
                <label>
                  {t("settings.ai_base_url")}
                  <input
                    value={draft.ai.base_url}
                    placeholder={aiProvider === "ollama" ? "http://localhost:11434" : "https://"}
                    onChange={(e) => setDraft({ ...draft, ai: { ...draft.ai, base_url: e.target.value } })}
                  />
                </label>
              </div>
            )}
            <div className="form-row">
              <label>
                {t("settings.ai_model")}
                <ModelPicker
                  t={t}
                  value={draft.ai.model}
                  models={aiModels}
                  onChange={(model) => setDraft({ ...draft, ai: { ...draft.ai, model } })}
                />
              </label>
              <button onClick={loadAiModels}>{t("settings.ai_load_models")}</button>
            </div>
            {showTranscribe && (
              <div className="form-row">
                <label>
                  {t("settings.ai_transcribe_model")}
                  <ModelPicker
                    t={t}
                    value={draft.ai.transcribe_model}
                    models={aiModels}
                    onChange={(transcribe_model) =>
                      setDraft({ ...draft, ai: { ...draft.ai, transcribe_model } })
                    }
                  />
                </label>
              </div>
            )}
            <div className="form-row">
              <button onClick={checkAi}>{t("settings.ai_check")}</button>
              {aiResult && <span>{aiResult}</span>}
            </div>
            {aiHint && <div className="form-row">{aiHint}</div>}
          </section>
        )}
        {tab === "flags" && (
          <section>
            <h3>
              {t("settings.flags")} <button onClick={addFlag}>{t("settings.add_flag")}</button>{" "}
              <button onClick={() => void importFlags()}>{t("settings.import_flags")}</button>{" "}
              <button onClick={() => void exportFlags()}>{t("settings.export_flags")}</button>
            </h3>
            {draft.flags.map((f) => (
              <div className="form-row" key={f.id}>
                <input
                  className="emoji-input"
                  value={f.emoji}
                  onChange={(e) => patchFlag(f.id, { emoji: e.target.value })}
                />
                <input
                  value={f.name}
                  onChange={(e) => patchFlag(f.id, { name: e.target.value })}
                />
                <button
                  className={capturing === f.id ? "recording" : ""}
                  onClick={() => setCapturing(capturing === f.id ? null : f.id)}
                >
                  {capturing === f.id ? t("settings.capture_hotkey") : f.hotkey || t("settings.assign_hotkey")}
                </button>
                <button
                  className="icon-btn"
                  title={t("settings.delete_flag")}
                  onClick={() => setDraft((d) => ({ ...d, flags: d.flags.filter((x) => x.id !== f.id) }))}
                >
                  ✕
                </button>
              </div>
            ))}
          </section>
        )}
        {tab === "apm" && (
          <ApmSettings
            t={t}
            apm={draft.apm}
            onChange={(apm: ApmConfig) => setDraft((d) => ({ ...d, apm }))}
          />
        )}
        {tab === "voice" && (
          <>
            <MicSettings
              t={t}
              mic={draft.mic}
              onChange={(mic: MicConfig) => setDraft((d) => ({ ...d, mic }))}
            />
            <SttSettings
              t={t}
              stt={draft.stt}
              onChange={(stt: SttConfig) => setDraft((d) => ({ ...d, stt }))}
            />
          </>
        )}
        {tab === "dynamic" && (
          <>
            <section>
              <h3>{t("dynamic.analysis")}</h3>
              <div className="form-col">
                <label className="field checkbox-field">
                  <input
                    type="checkbox"
                    checked={draft.dynamic.auto}
                    onChange={(e) =>
                      setDraft((d) => ({ ...d, dynamic: { ...d.dynamic, auto: e.target.checked } }))
                    }
                  />
                  <span className="field-label">{t("dynamic.auto")}</span>
                  <span className="dim">{t("dynamic.auto_hint")}</span>
                </label>
                <div className="field">
                  <span className="field-label">{t("dynamic.mode")}</span>
                  <div className="field-row">
                    <label className="radio-field">
                      <input
                        type="radio"
                        name="dynamic-mode"
                        checked={draft.dynamic.mode === "keyframes"}
                        onChange={() =>
                          setDraft((d) => ({ ...d, dynamic: { ...d.dynamic, mode: "keyframes" } }))
                        }
                      />
                      {t("dynamic.mode_keyframes")}
                    </label>
                    <label className="radio-field">
                      <input
                        type="radio"
                        name="dynamic-mode"
                        checked={draft.dynamic.mode === "every_nth"}
                        onChange={() =>
                          setDraft((d) => ({ ...d, dynamic: { ...d.dynamic, mode: "every_nth" } }))
                        }
                      />
                      {t("dynamic.mode_every_nth")}
                    </label>
                    {draft.dynamic.mode === "every_nth" && (
                      <label className="radio-field">
                        <input
                          type="number"
                          className="number-input"
                          min={1}
                          max={600}
                          value={draft.dynamic.stride}
                          onChange={(e) =>
                            setDraft((d) => ({
                              ...d,
                              dynamic: {
                                ...d.dynamic,
                                stride: Math.min(600, Math.max(1, Number(e.target.value) || 1)),
                              },
                            }))
                          }
                        />
                        {t("dynamic.stride_suffix")}
                      </label>
                    )}
                  </div>
                  <span className="dim">
                    {draft.dynamic.mode === "keyframes"
                      ? t("dynamic.mode_keyframes_hint")
                      : t("dynamic.mode_every_nth_hint")}
                  </span>
                </div>
                <label className="field">
                  <span className="field-label">
                    {t("dynamic.matrix_size", draft.dynamic.matrix_size)}
                  </span>
                  <input
                    type="range"
                    min={8}
                    max={128}
                    step={8}
                    value={draft.dynamic.matrix_size}
                    onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        dynamic: { ...d.dynamic, matrix_size: Number(e.target.value) },
                      }))
                    }
                  />
                  <span className="dim">{t("dynamic.matrix_size_hint")}</span>
                </label>
              </div>
            </section>
          </>
        )}
        {tab === "timeline" && (
          <>
            <section>
              <h3>{t("timeline.style")}</h3>
              <div className="form-col">
                <div className="field-row">
                  <label className="radio-field">
                    <input
                      type="radio"
                      name="heat-style"
                      checked={draft.timeline.style === "bars"}
                      onChange={() =>
                        setDraft((d) => ({ ...d, timeline: { ...d.timeline, style: "bars" } }))
                      }
                    />
                    {t("timeline.style_bars")}
                  </label>
                  <label className="radio-field">
                    <input
                      type="radio"
                      name="heat-style"
                      checked={draft.timeline.style === "curve"}
                      onChange={() =>
                        setDraft((d) => ({ ...d, timeline: { ...d.timeline, style: "curve" } }))
                      }
                    />
                    {t("timeline.style_curve")}
                  </label>
                  <label className="radio-field">
                    <input
                      type="radio"
                      name="heat-style"
                      checked={draft.timeline.style === "filled"}
                      onChange={() =>
                        setDraft((d) => ({ ...d, timeline: { ...d.timeline, style: "filled" } }))
                      }
                    />
                    {t("timeline.style_filled")}
                  </label>
                </div>
                <label className="field">
                  <span className="field-label">
                    {t("timeline.opacity", draft.timeline.opacity)}
                  </span>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    value={draft.timeline.opacity}
                    onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        timeline: { ...d.timeline, opacity: Number(e.target.value) },
                      }))
                    }
                  />
                  <span className="dim">{t("timeline.opacity_hint")}</span>
                </label>
                <div className="field">
                  <span className="field-label">{t("timeline.colors")}</span>
                  <div className="color-grid">
                    {(
                      [
                        ["color_flags", "timeline.color_flags"],
                        ["color_apm", "timeline.color_apm"],
                        ["color_mic", "timeline.color_mic"],
                        ["color_dyn", "timeline.color_dyn"],
                      ] as const
                    ).map(([key, labelKey]) => (
                      <label key={key} className="color-field">
                        <input
                          type="color"
                          value={draft.timeline[key]}
                          onChange={(e) =>
                            setDraft((d) => ({
                              ...d,
                              timeline: { ...d.timeline, [key]: e.target.value },
                            }))
                          }
                        />
                        <span className="track-key" data-track={key.replace("color_", "")}>{t(labelKey)}</span>
                      </label>
                    ))}
                  </div>
                </div>
              </div>
            </section>
          </>
        )}
        </div>
        {error && <div className="bad">{error}</div>}
        <div className="modal-actions">
          {!dirty && <span className="dim">{t("settings.saved")}</span>}
          <button onClick={() => onClose()}>{t("settings.cancel")}</button>
          <button className="primary" onClick={save}>
            {t("settings.save")}
          </button>
        </div>
      </div>
    </div>
  );
}
