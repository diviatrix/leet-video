import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import type { TFn } from "./i18n";
import WorkProgress from "./WorkProgress";

interface Props {
  t: TFn;
  onDecline: () => void;
  onInstalled: (path: string) => void;
}

export default function FfmpegPrompt({ t, onDecline, onInstalled }: Props) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [dl, setDl] = useState<{ received: number; total: number } | null>(null);

  useEffect(() => {
    const un = listen<{ received: number; total: number }>("ffmpeg-download", (e) =>
      setDl(e.payload),
    );
    return () => {
      void un.then((f) => f());
    };
  }, []);

  const install = async () => {
    setBusy(true);
    setError(null);
    setDl(null);
    try {
      onInstalled(await api.installFfmpeg());
    } catch (e) {
      setError(t("help.install_failed", String(e)));
    } finally {
      setBusy(false);
      setDl(null);
    }
  };
  const percent = dl && dl.total > 0 ? Math.round((dl.received / dl.total) * 100) : 0;
  return (
    <div className="modal-backdrop">
      <div className="modal">
        <h2>{t("prompt.ffmpeg_title")}</h2>
        <p>{t("prompt.ffmpeg_body")}</p>
        {busy &&
          (dl ? (
            <WorkProgress label={t("prompt.downloading")} value={percent} />
          ) : (
            <p className="dim">{t("prompt.downloading")}</p>
          ))}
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
