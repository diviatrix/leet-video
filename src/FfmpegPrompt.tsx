import { reportError } from "./errors";
import { useState } from "react";
import { Button, Notice } from "./ui/kit";
import { useTauriEvent } from "./useTauriEvent";
import { api } from "./api";
import type { TFn } from "./i18n";
import WorkProgress from "./WorkProgress";
import Modal from "./ui/Modal";

interface Props {
  t: TFn;
  onDecline: () => void;
  onInstalled: (path: string) => void;
}

export default function FfmpegPrompt({ t, onDecline, onInstalled }: Props) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [dl, setDl] = useState<{ received: number; total: number } | null>(null);

  useTauriEvent<{ received: number; total: number }>("ffmpeg-download", setDl);

  const install = async () => {
    setBusy(true);
    setError(null);
    setDl(null);
    await api
      .installFfmpeg()
      .then(onInstalled)
      .catch((e) => {
        reportError(e);
        setError(t("help.install_failed", String(e)));
      })
      .finally(() => {
        setBusy(false);
        setDl(null);
      });
  };
  const percent =
    dl && dl.total > 0 ? Math.min(100, Math.round((dl.received / dl.total) * 100)) : 0;
  return (
    <Modal title={t("prompt.ffmpeg_title")} onClose={onDecline}>
        <p>{t("prompt.ffmpeg_body")}</p>
        {busy &&
          (dl ? (
            <WorkProgress label={t("prompt.downloading")} value={percent} />
          ) : (
            <p className="dim">{t("prompt.downloading")}</p>
          ))}
        {error && <Notice>{error}</Notice>}
        <div className="modal-actions">
          <Button onClick={onDecline} disabled={busy}>
            {t("prompt.decline")}
          </Button>
          <Button variant="primary" onClick={() => void install()} disabled={busy}>
            {t("prompt.download")}
          </Button>
        </div>
    </Modal>
  );
}
