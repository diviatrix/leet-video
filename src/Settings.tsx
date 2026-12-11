import { useEffect, useState } from "react";
import { api } from "./api";
import ModelPicker from "./ModelPicker";
import ApmSettings from "./ApmSettings";
import MicSettings from "./MicSettings";
import SttSettings from "./SttSettings";
import DynamicSettings from "./DynamicSettings";
import Tabs from "./Tabs";
import DepsPanel from "./DepsPanel";
import HelpPanel from "./HelpPanel";
import type { TFn } from "./i18n";
import type {
  AiConfig,
  AiModel,
  ApmConfig,
  AudioSource,
  CloseBehavior,
  ExportPreset,
  Config,
  FlagDef,
  Language,
  MicConfig,
  SttConfig,
  SubtitlePosition,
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
type TabId =
  | "general"
  | "flags"
  | "apm"
  | "voice"
  | "video"
  | "chat"
  | "timeline"
  | "ai"
  | "deps"
  | "help";
interface Props {
  t: TFn;
  config: Config;
  initialTab?: string;
  onClose: () => void;
  onSaved: (saved: Config) => void;
  videoAudio: { processed: boolean; stale: boolean } | null;
  videoAudioBusy: boolean;
  onAnalyzeVideoAudio: () => void;
}
export default function Settings({
  t,
  config,
  initialTab,
  onClose,
  onSaved,
  videoAudio,
  videoAudioBusy,
  onAnalyzeVideoAudio,
}: Props) {
  const [draft, setDraft] = useState<Config>(() => JSON.parse(JSON.stringify(config)));
  const [tab, setTab] = useState<TabId>((initialTab as TabId) ?? "general");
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
  const patchFlag = (id: string, update: Partial<FlagDef>) =>
    setDraft((d) => ({
      ...d,
      flags: d.flags.map((f) => (f.id === id ? { ...f, ...update } : f)),
    }));
  const [presetName, setPresetName] = useState("");
  const applyPreset = (p: ExportPreset) =>
    setDraft((d) => ({
      ...d,
      export: {
        ...d.export,
        codec: p.codec,
        quality: p.quality,
        container: p.container,
        fast_copy: p.fast_copy,
        subtitles: { ...p.subtitles },
      },
    }));
  const setDefaultPreset = (id: string) =>
    setDraft((d) => ({
      ...d,
      export: {
        ...d.export,
        presets: d.export.presets.map((p) => ({ ...p, default: p.id === id })),
      },
    }));
  const deletePreset = (id: string) =>
    setDraft((d) => ({
      ...d,
      export: { ...d.export, presets: d.export.presets.filter((p) => p.id !== id) },
    }));
  const saveCurrentAsPreset = () =>
    setDraft((d) => ({
      ...d,
      export: {
        ...d.export,
        presets: [
          ...d.export.presets,
          {
            id: `preset_${Date.now().toString(36)}`,
            name: presetName.trim(),
            codec: d.export.codec,
            quality: d.export.quality,
            container: d.export.container,
            fast_copy: d.export.fast_copy,
            subtitles: { ...d.export.subtitles },
            default: d.export.presets.length === 0,
          },
        ],
      },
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
        <button type="button" className="modal-close" title={t("settings.close")} onClick={() => onClose()}>
          ✕
        </button>
        <Tabs
          tabs={[
            { id: "general", label: t("settings.tab_general") },
            { id: "flags", label: t("settings.tab_flags") },
            { id: "apm", label: t("settings.tab_apm") },
            { id: "voice", label: t("settings.tab_voice") },
            { id: "video", label: t("settings.tab_video") },
            { id: "chat", label: t("settings.tab_chat") },
            { id: "timeline", label: t("settings.tab_timeline") },
            { id: "ai", label: t("settings.tab_ai") },
            { id: "deps", label: t("deps.title") },
            { id: "help", label: t("help.title") },
          ]}
          active={tab}
          onSelect={(id) => setTab(id as typeof tab)}
        />
        <div className="modal-body">
        {tab === "general" && (
          <>
            <section>
              <h3>{t("settings.obs")}</h3>
              <div className="field-row">
                <label className="field">
                  <span className="field-label">{t("settings.host")}</span>
                  <input
                    value={draft.obs.host}
                    onChange={(e) => setDraft((d) => ({ ...d, obs: { ...d.obs, host: e.target.value } }))}
                  />
                </label>
                <label className="field">
                  <span className="field-label">{t("settings.port")}</span>
                  <input
                    type="number"
                    value={draft.obs.port}
                    onChange={(e) =>
                      setDraft((d) => ({ ...d, obs: { ...d.obs, port: Number(e.target.value) || 4455 } }))
                    }
                  />
                </label>
                <label className="field">
                  <span className="field-label">{t("settings.password")}</span>
                  <input
                    type="password"
                    value={draft.obs.password}
                    onChange={(e) => setDraft((d) => ({ ...d, obs: { ...d.obs, password: e.target.value } }))}
                  />
                </label>
              </div>
            </section>
            <section>
              <h3>{t("settings.window")}</h3>
              <label className="field">
                <span className="field-label">{t("settings.close_behavior")}</span>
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
                <span className="dim">{t("settings.close_hint")}</span>
              </label>
            </section>
            <section>
              <h3>{t("settings.language")}</h3>
              <label className="field">
                <select
                  value={draft.ui.language}
                  onChange={(e) =>
                    setDraft((d) => ({ ...d, ui: { ...d.ui, language: e.target.value as Language } }))
                  }
                >
                  <option value="en">English</option>
                  <option value="ru">Русский</option>
                </select>
              </label>
            </section>
            <section>
              <h3>{t("data.title")}</h3>
              <div className="form-col">
                <div className="field">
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
                </div>
                <label className="checkbox-field">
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
                  <span className="field-label">{t("data.same_as_records")}</span>
                  <span className="dim">{t("data.same_as_records_hint")}</span>
                </label>
              </div>
            </section>
            <section>
              <h3>{t("settings.export")}</h3>
              <div className="form-col">
                <div className="field">
                  <div className="field-row">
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
                </div>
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
          </>
        )}
        {tab === "chat" && (
          <section>
            <h3>{t("chat.title")}</h3>
            <div className="form-col">
              <label className="field">
                <input
                  type="checkbox"
                  checked={draft.chat.enabled}
                  onChange={(e) =>
                    setDraft((d) => ({ ...d, chat: { ...d.chat, enabled: e.target.checked } }))
                  }
                />
                {t("chat.enabled")}
              </label>
              <label className="field">
                <span className="field-label">{t("chat.platform")}</span>
                <select
                  value={draft.chat.platform}
                  onChange={(e) =>
                    setDraft((d) => ({
                      ...d,
                      chat: {
                        ...d.chat,
                        platform: e.target.value === "youtube" ? "youtube" : "twitch",
                      },
                    }))
                  }
                >
                  <option value="twitch">Twitch</option>
                  <option value="youtube">YouTube</option>
                </select>
              </label>
              <label className="field">
                <span className="field-label">
                  {t(
                    draft.chat.platform === "twitch"
                      ? "chat.channel_twitch"
                      : "chat.channel_youtube",
                  )}
                </span>
                <input
                  value={draft.chat.channel}
                  onChange={(e) =>
                    setDraft((d) => ({ ...d, chat: { ...d.chat, channel: e.target.value } }))
                  }
                />
                <span className="dim">
                  {t(
                    draft.chat.platform === "twitch"
                      ? "chat.channel_twitch_hint"
                      : "chat.channel_youtube_hint",
                  )}
                </span>
              </label>
              <div className="field">
                <span className="field-label">{t("chat.geometry")}</span>
                <div className="crop-row">
                  {(["x", "y", "w", "h"] as const).map((key) => (
                    <label key={key}>
                      {key}
                      <input
                        type="range"
                        min={0}
                        max={100}
                        value={Math.round(draft.chat[key] * 100)}
                        onChange={(e) =>
                          setDraft((d) => ({
                            ...d,
                            chat: { ...d.chat, [key]: Number(e.target.value) / 100 },
                          }))
                        }
                      />
                    </label>
                  ))}
                  <label>
                    {t("chat.opacity")}
                    <input
                      type="range"
                      min={5}
                      max={100}
                      value={Math.round(draft.chat.opacity * 100)}
                      onChange={(e) =>
                        setDraft((d) => ({
                          ...d,
                          chat: { ...d.chat, opacity: Number(e.target.value) / 100 },
                        }))
                      }
                    />
                  </label>
                </div>
              </div>
              <div className="field-row">
                <button
                  type="button"
                  onClick={() => void api.chatOverlayOpen().catch((e) => setError(String(e)))}
                >
                  {t("chat.show")}
                </button>
                <button
                  type="button"
                  onClick={() => void api.chatOverlayClose().catch((e) => setError(String(e)))}
                >
                  {t("chat.hide")}
                </button>
              </div>
              <span className="dim">{t("chat.hint")}</span>
            </div>
          </section>
        )}
        {tab === "deps" && <DepsPanel t={t} />}
        {tab === "help" && <HelpPanel t={t} />}
        {tab === "ai" && (
          <section>
            <h3>{t("settings.ai")}</h3>
            <div className="form-col">
              <label className="field">
                <span className="field-label">{t("settings.ai_provider")}</span>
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
              {showAiKey && (
                <label className="field">
                  <span className="field-label">{t("settings.ai_api_key")}</span>
                  <input
                    type="password"
                    value={draft.ai.api_key}
                    onChange={(e) => setDraft({ ...draft, ai: { ...draft.ai, api_key: e.target.value } })}
                  />
                </label>
              )}
              {showAiBaseUrl && (
                <label className="field">
                  <span className="field-label">{t("settings.ai_base_url")}</span>
                  <input
                    value={draft.ai.base_url}
                    placeholder={aiProvider === "ollama" ? "http://localhost:11434" : "https://"}
                    onChange={(e) => setDraft({ ...draft, ai: { ...draft.ai, base_url: e.target.value } })}
                  />
                </label>
              )}
              <div className="field">
                <span className="field-label">{t("settings.ai_model")}</span>
                <div className="field-row">
                  <ModelPicker
                    t={t}
                    value={draft.ai.model}
                    models={aiModels}
                    onChange={(model) => setDraft({ ...draft, ai: { ...draft.ai, model } })}
                  />
                  <button type="button" onClick={loadAiModels}>
                    {t("settings.ai_load_models")}
                  </button>
                </div>
              </div>
              <div className="form-row">
                <button type="button" onClick={checkAi}>
                  {t("settings.ai_check")}
                </button>
                {aiResult && <span>{aiResult}</span>}
              </div>
              {aiHint && (
                <div className="form-row">
                  <span className="dim">{aiHint}</span>
                </div>
              )}
            </div>
          </section>
        )}
        {tab === "flags" && (
          <section>
            <h3>{t("settings.flags")}</h3>
            <div className="form-row">
              <button type="button" onClick={addFlag}>
                {t("settings.add_flag")}
              </button>
              <button type="button" onClick={() => void importFlags()}>
                {t("settings.import_flags")}
              </button>
              <button type="button" onClick={() => void exportFlags()}>
                {t("settings.export_flags")}
              </button>
            </div>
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
                  type="button"
                  className={capturing === f.id ? "recording" : ""}
                  onClick={() => setCapturing(capturing === f.id ? null : f.id)}
                >
                  {capturing === f.id ? t("settings.capture_hotkey") : f.hotkey || t("settings.assign_hotkey")}
                </button>
                <button
                  type="button"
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
            <section>
              <h3>{t("settings.audio_source")}</h3>
              <div className="form-col">
                <label className="field">
                  <span className="field-label">{t("settings.audio_source")}</span>
                  <select
                    value={draft.timeline.audio_source}
                    onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        timeline: {
                          ...d.timeline,
                          audio_source: e.target.value as AudioSource,
                        },
                      }))
                    }
                  >
                    <option value="microphone">{t("settings.audio_source_mic")}</option>
                    <option value="video">{t("settings.audio_source_video")}</option>
                  </select>
                  <span className="dim">{t("settings.audio_source_hint")}</span>
                </label>
                {draft.timeline.audio_source === "video" && (
                  <div className="field-row">
                    <span className="dim">
                      {videoAudioBusy
                        ? t("tracks.analyzing", 0)
                        : !videoAudio || !videoAudio.processed
                          ? t("tracks.not_analyzed")
                          : videoAudio.stale
                            ? t("tracks.stale")
                            : t("tracks.analyzed")}
                    </span>
                    <button type="button" onClick={onAnalyzeVideoAudio} disabled={videoAudioBusy}>
                      {t("tracks.analyze")}
                    </button>
                  </div>
                )}
              </div>
            </section>
            <MicSettings
              t={t}
              mic={draft.mic}
              onChange={(mic: MicConfig) => setDraft((d) => ({ ...d, mic }))}
            />
            <SttSettings
              t={t}
              stt={draft.stt}
              onChange={(stt: SttConfig) => setDraft((d) => ({ ...d, stt }))}
              aiModels={aiModels}
              onLoadModels={loadAiModels}
              aiHint={aiHint}
              transcribeModel={draft.ai.transcribe_model}
              onTranscribeModelChange={(transcribe_model) =>
                setDraft({ ...draft, ai: { ...draft.ai, transcribe_model } })
              }
            />
          </>
        )}
        {tab === "video" && (
          <>
            <section>
              <h3>{t("settings.presets")}</h3>
              <div className="form-col">
                <span className="dim">{t("settings.presets_hint")}</span>
                {draft.export.presets.map((p) => (
                  <div className="field-row" key={p.id}>
                    <span className="field-label">
                      {p.default ? "★ " : ""}
                      {p.name}
                    </span>
                    <button type="button" onClick={() => applyPreset(p)}>
                      {t("settings.presets_apply")}
                    </button>
                    <button
                      type="button"
                      title={t("settings.presets_default")}
                      onClick={() => setDefaultPreset(p.id)}
                    >
                      {p.default ? "★" : "☆"}
                    </button>
                    <button
                      type="button"
                      title={t("settings.presets_delete")}
                      onClick={() => deletePreset(p.id)}
                    >
                      ✕
                    </button>
                  </div>
                ))}
                <div className="field-row">
                  <input
                    value={presetName}
                    onChange={(e) => setPresetName(e.target.value)}
                    placeholder={t("settings.presets_name")}
                  />
                  <button type="button" onClick={saveCurrentAsPreset} disabled={!presetName.trim()}>
                    {t("settings.presets_save")}
                  </button>
                </div>
              </div>
            </section>
            <section>
              <h3>{t("settings.export")}</h3>
              <div className="form-col">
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
                    checked={draft.export.subtitles.enabled}
                    disabled={draft.export.fast_copy}
                    onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        export: {
                          ...d.export,
                          subtitles: { ...d.export.subtitles, enabled: e.target.checked },
                        },
                      }))
                    }
                  />
                  <span className="field-label">{t("settings.subtitles")}</span>
                  <span className="dim">
                    {draft.export.fast_copy ? t("settings.subtitles_unused") : t("settings.subtitles_hint")}
                  </span>
                </label>
                {draft.export.subtitles.enabled && (
                  <>
                    <label className="field">
                      <span className="field-label">
                        {t("settings.subtitles_size", draft.export.subtitles.size)}
                      </span>
                      <input
                        type="range"
                        min={2}
                        max={20}
                        value={draft.export.subtitles.size}
                        disabled={draft.export.fast_copy}
                        onChange={(e) =>
                          setDraft((d) => ({
                            ...d,
                            export: {
                              ...d.export,
                              subtitles: { ...d.export.subtitles, size: Number(e.target.value) },
                            },
                          }))
                        }
                      />
                    </label>
                    <label className="field">
                      <span className="field-label">{t("settings.subtitles_position")}</span>
                      <select
                        value={draft.export.subtitles.position}
                        disabled={draft.export.fast_copy}
                        onChange={(e) =>
                          setDraft((d) => ({
                            ...d,
                            export: {
                              ...d.export,
                              subtitles: {
                                ...d.export.subtitles,
                                position: e.target.value as SubtitlePosition,
                              },
                            },
                          }))
                        }
                      >
                        <option value="bottom">{t("settings.subtitles_bottom")}</option>
                        <option value="top">{t("settings.subtitles_top")}</option>
                      </select>
                    </label>
                  </>
                )}
                <label className="field checkbox-field">
                  <input
                    type="checkbox"
                    checked={draft.export.watermark.enabled}
                    disabled={draft.export.fast_copy}
                    onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        export: {
                          ...d.export,
                          watermark: { ...d.export.watermark, enabled: e.target.checked },
                        },
                      }))
                    }
                  />
                  <span className="field-label">{t("settings.watermark")}</span>
                  <span className="dim">
                    {draft.export.fast_copy
                      ? t("settings.watermark_unused")
                      : t("settings.watermark_hint")}
                  </span>
                </label>
                {draft.export.watermark.enabled && (
                  <>
                    <div className="field-row">
                      <input
                        value={draft.export.watermark.image}
                        readOnly
                        placeholder={t("settings.watermark_image")}
                      />
                      <button
                        type="button"
                        disabled={draft.export.fast_copy}
                        onClick={() => {
                          void api.pickFile("image").then((path) => {
                            if (path) {
                              setDraft((d) => ({
                                ...d,
                                export: {
                                  ...d.export,
                                  watermark: { ...d.export.watermark, image: path },
                                },
                              }));
                            }
                          });
                        }}
                      >
                        {t("settings.watermark_pick")}
                      </button>
                    </div>
                    <label className="field">
                      <span className="field-label">
                        {t("settings.watermark_x", Math.round(draft.export.watermark.x * 100))}
                      </span>
                      <input
                        type="range"
                        min={0}
                        max={100}
                        value={Math.round(draft.export.watermark.x * 100)}
                        disabled={draft.export.fast_copy}
                        onChange={(e) =>
                          setDraft((d) => ({
                            ...d,
                            export: {
                              ...d.export,
                              watermark: {
                                ...d.export.watermark,
                                x: Number(e.target.value) / 100,
                              },
                            },
                          }))
                        }
                      />
                    </label>
                    <label className="field">
                      <span className="field-label">
                        {t("settings.watermark_y", Math.round(draft.export.watermark.y * 100))}
                      </span>
                      <input
                        type="range"
                        min={0}
                        max={100}
                        value={Math.round(draft.export.watermark.y * 100)}
                        disabled={draft.export.fast_copy}
                        onChange={(e) =>
                          setDraft((d) => ({
                            ...d,
                            export: {
                              ...d.export,
                              watermark: {
                                ...d.export.watermark,
                                y: Number(e.target.value) / 100,
                              },
                            },
                          }))
                        }
                      />
                    </label>
                    <label className="field">
                      <span className="field-label">
                        {t("settings.watermark_scale", Math.round(draft.export.watermark.scale * 100))}
                      </span>
                      <input
                        type="range"
                        min={2}
                        max={50}
                        value={Math.round(draft.export.watermark.scale * 100)}
                        disabled={draft.export.fast_copy}
                        onChange={(e) =>
                          setDraft((d) => ({
                            ...d,
                            export: {
                              ...d.export,
                              watermark: {
                                ...d.export.watermark,
                                scale: Number(e.target.value) / 100,
                              },
                            },
                          }))
                        }
                      />
                    </label>
                    <label className="field">
                      <span className="field-label">
                        {t("settings.watermark_opacity", Math.round(draft.export.watermark.opacity * 100))}
                      </span>
                      <input
                        type="range"
                        min={0}
                        max={100}
                        value={Math.round(draft.export.watermark.opacity * 100)}
                        disabled={draft.export.fast_copy}
                        onChange={(e) =>
                          setDraft((d) => ({
                            ...d,
                            export: {
                              ...d.export,
                              watermark: {
                                ...d.export.watermark,
                                opacity: Number(e.target.value) / 100,
                              },
                            },
                          }))
                        }
                      />
                    </label>
                  </>
                )}
              </div>
            </section>
            <section>
              <h3>{t("dynamic.analysis")}</h3>
              <DynamicSettings
                t={t}
                value={draft.dynamic}
                onChange={(dynamic) => setDraft((d) => ({ ...d, dynamic }))}
              />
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
          <button type="button" onClick={() => onClose()}>{t("settings.cancel")}</button>
          <button type="button" className="primary" onClick={save}>
            {t("settings.save")}
          </button>
        </div>
      </div>
    </div>
  );
}
