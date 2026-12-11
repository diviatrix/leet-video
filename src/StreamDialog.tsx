import { useEffect, useState } from "react";
import { api } from "./api";
import type { TFn } from "./i18n";
import type { Config, StreamSettingsInfo } from "./types";

interface Props {
  t: TFn;
  config: Config;
  onClose: () => void;
  onConfirm: (draft: Config) => Promise<void>;
}

export default function StreamDialog({ t, config, onClose, onConfirm }: Props) {
  const [draft, setDraft] = useState<Config>(config);
  const [info, setInfo] = useState<StreamSettingsInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let alive = true;
    void api
      .streamSettings()
      .then((res) => {
        if (alive) setInfo(res);
      })
      .catch((e) => {
        if (alive) setError(String(e));
      });
    return () => {
      alive = false;
    };
  }, []);

  const confirm = () => {
    setBusy(true);
    setError(null);
    onConfirm(draft)
      .then(() => onClose())
      .catch((e) => setError(String(e)))
      .finally(() => setBusy(false));
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <h2>{t("stream_dialog.title")}</h2>
        <button type="button" className="modal-close" title={t("stream_dialog.cancel")} onClick={onClose}>
          ✕
        </button>
        <section>
          <h3>{t("stream_dialog.destination")}</h3>
          {info && !info.connected && <div className="notice">{info.error ?? t("stream_dialog.no_obs")}</div>}
          {info?.connected && (
            <div className="form-col">
              <div className="field-row">
                <span className="field-label">{t("stream_dialog.service")}</span>
                <span>{info.service || "—"}</span>
              </div>
              <div className="field-row">
                <span className="field-label">{t("stream_dialog.server")}</span>
                <span>{info.server || "—"}</span>
              </div>
              <div className="field-row">
                <span className="field-label">{t("stream_dialog.key")}</span>
                <span>{info.key_set ? t("stream_dialog.key_set") : t("stream_dialog.key_missing")}</span>
              </div>
              <div className="field-row">
                <span className="field-label">{t("stream_dialog.canvas")}</span>
                <span>
                  {info.width}×{info.height} @ {Math.round(info.fps)} fps
                </span>
              </div>
            </div>
          )}
        </section>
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
                onChange={(e) =>
                  setDraft((d) => ({ ...d, obs: { ...d.obs, password: e.target.value } }))
                }
              />
            </label>
          </div>
        </section>
        <section>
          <h3>{t("chat.title")}</h3>
          <div className="field-row">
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
            </label>
          </div>
        </section>
        <div className="dim">{t("stream_dialog.check_hint")}</div>
        {error && <div className="notice">{error}</div>}
        <div className="field-row">
          <button type="button" onClick={onClose}>
            {t("stream_dialog.cancel")}
          </button>
          <button type="button" onClick={confirm} disabled={busy}>
            {t("stream_dialog.go_live")}
          </button>
        </div>
      </div>
    </div>
  );
}
