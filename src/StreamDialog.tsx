import { useEffect, useState } from "react";
import { api } from "./api";
import type { TFn } from "./i18n";
import type { Config, StreamSettingsInfo } from "./types";
import Modal from "./ui/Modal";
import ObsFields from "./ui/ObsFields";
import ChatFields from "./ui/ChatFields";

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
    <Modal
      title={t("stream_dialog.title")}
      closeTitle={t("stream_dialog.cancel")}
      closeButton
      backdropCloses
      onClose={onClose}
    >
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
        <ObsFields t={t} obs={draft.obs} onChange={(obs) => setDraft((d) => ({ ...d, obs }))} />
      </section>
      <section>
        <h3>{t("chat.title")}</h3>
        <ChatFields t={t} chat={draft.chat} onChange={(chat) => setDraft((d) => ({ ...d, chat }))} />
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
    </Modal>
  );
}
