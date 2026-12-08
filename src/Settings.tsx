import { useEffect, useState } from "react";
import { api } from "./api";
import ApmSettings from "./ApmSettings";
import MicSettings from "./MicSettings";
import type { TFn } from "./i18n";
import type { ApmConfig, Config, DepsStatus, FlagDef, Language, MicConfig } from "./types";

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
  onClose: (saved: Config | null) => void;
}

export default function Settings({ t, config, onClose }: Props) {
  const [draft, setDraft] = useState<Config>(() => JSON.parse(JSON.stringify(config)));
  const [tab, setTab] = useState<"general" | "apm" | "mic">("general");
  const [deps, setDeps] = useState<DepsStatus | null>(null);
  const [depsBusy, setDepsBusy] = useState(false);
  const [depsInstalled, setDepsInstalled] = useState<string | null>(null);
  const [depsError, setDepsError] = useState<string | null>(null);
  const [capturing, setCapturing] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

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
      onClose(draft);
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <div className="modal-backdrop" onClick={() => onClose(null)}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <h2>{t("settings.title")}</h2>

        <div className="tabs">
          <button
            className={tab === "general" ? "tab active" : "tab"}
            onClick={() => setTab("general")}
          >
            {t("settings.tab_general")}
          </button>
          <button className={tab === "apm" ? "tab active" : "tab"} onClick={() => setTab("apm")}>
            {t("settings.tab_apm")}
          </button>
          <button className={tab === "mic" ? "tab active" : "tab"} onClick={() => setTab("mic")}>
            {t("settings.tab_mic")}
          </button>
        </div>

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
              <h3>
                {t("settings.flags")} <button onClick={addFlag}>{t("settings.add_flag")}</button>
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

            <section>
              <h3>{t("settings.export")}</h3>
              <div className="form-row">
                <label>
                  {t("settings.export_dir")}
                  <div className="row">
                    <input
                      value={draft.export.dir}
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
                      onClick={() => setDraft((d) => ({ ...d, export: { ...d.export, dir: "" } }))}
                    >
                      {t("settings.reset")}
                    </button>
                  </div>
                </label>
                <label>
                  {t("settings.codec")}
                  <select
                    value={draft.export.codec}
                    onChange={(e) =>
                      setDraft((d) => ({ ...d, export: { ...d.export, codec: e.target.value as "h264" | "h265" } }))
                    }
                  >
                    <option value="h264">h264</option>
                    <option value="h265">h265</option>
                  </select>
                </label>
                <label>
                  {t("settings.quality", draft.export.quality)}
                  <input
                    type="range"
                    min={0}
                    max={100}
                    value={draft.export.quality}
                    onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        export: { ...d.export, quality: Number(e.target.value) },
                      }))
                    }
                  />
                  <span className="dim">{t("settings.quality_hint")}</span>
                </label>
                <label>
                  {t("settings.container")}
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
                </label>
                <label>
                  <input
                    type="checkbox"
                    checked={draft.export.fast_copy}
                    onChange={(e) =>
                      setDraft((d) => ({ ...d, export: { ...d.export, fast_copy: e.target.checked } }))
                    }
                  />
                  {t("settings.fast_copy")}
                </label>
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
              <h3>{t("dynamic.title")}</h3>
              <div className="form-row">
                <label>
                  <input
                    type="checkbox"
                    checked={draft.dynamic.auto}
                    onChange={(e) =>
                      setDraft((d) => ({ ...d, dynamic: { ...d.dynamic, auto: e.target.checked } }))
                    }
                  />
                  {t("dynamic.auto")}
                </label>
                <span className="dim">{t("dynamic.auto_hint")}</span>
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

        {tab === "apm" && (
          <ApmSettings
            t={t}
            apm={draft.apm}
            onChange={(apm: ApmConfig) => setDraft((d) => ({ ...d, apm }))}
          />
        )}

        {tab === "mic" && (
          <MicSettings
            t={t}
            mic={draft.mic}
            onChange={(mic: MicConfig) => setDraft((d) => ({ ...d, mic }))}
          />
        )}

        {error && <div className="bad">{error}</div>}

        <div className="modal-actions">
          <button onClick={() => onClose(null)}>{t("settings.cancel")}</button>
          <button className="primary" onClick={save}>
            {t("settings.save")}
          </button>
        </div>
      </div>
    </div>
  );
}
