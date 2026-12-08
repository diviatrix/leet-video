import { useState } from "react";
import { api } from "./api";
import type { TFn } from "./i18n";

interface Props {
  t: TFn;
  onDecline: () => void;
  onInstalled: (path: string) => void;
}

export default function FfmpegPrompt({ t, onDecline, onInstalled }: Props) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const install = async () => {
    setBusy(true);
    setError(null);
    try {
      onInstalled(await api.installFfmpeg());
    } catch (e) {
      setError(t("help.install_failed", String(e)));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-backdrop">
      <div className="modal">
        <h2>{t("prompt.ffmpeg_title")}</h2>
        <p>{t("prompt.ffmpeg_body")}</p>
        {busy && <p className="dim">{t("prompt.downloading")}</p>}
        {error && <div className="bad">{error}</div>}
        <div className="modal-actions">
          <button type="button" onClick={onDecline} disabled={busy}>
            {t("prompt.decline")}
          </button>
          <button
            type="button"
            className="primary"
            onClick={() => void install()}
            disabled={busy}
          >
            {t("prompt.download")}
          </button>
        </div>
      </div>
    </div>
  );
}
