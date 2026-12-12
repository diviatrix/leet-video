import type { TFn } from "./i18n";
import { Button } from "./ui/kit";
import Modal from "./ui/Modal";

interface Props {
  t: TFn;
  video: string;
  onOpen: () => void;
  onDismiss: () => void;
}

export default function RecordPrompt({ t, video, onOpen, onDismiss }: Props) {
  const name = video.split(/[\\/]/).pop() ?? video;
  return (
    <Modal title={t("prompt.record_title")} onClose={onDismiss}>
        <p>{t("prompt.record_body", name)}</p>
        <div className="modal-actions">
          <Button onClick={onDismiss}>
            {t("prompt.decline")}
          </Button>
          <Button variant="primary" onClick={onOpen}>
            {t("app.open_video")}
          </Button>
        </div>
    </Modal>
  );
}
