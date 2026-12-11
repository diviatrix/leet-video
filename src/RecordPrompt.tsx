import type { TFn } from "./i18n";

interface Props {
  t: TFn;
  video: string;
  onOpen: () => void;
  onDismiss: () => void;
}

export default function RecordPrompt({ t, video, onOpen, onDismiss }: Props) {
  const name = video.split(/[\\/]/).pop() ?? video;
  return (
    <div className="modal-backdrop">
      <div className="modal">
        <h2>{t("prompt.record_title")}</h2>
        <p>{t("prompt.record_body", name)}</p>
        <div className="modal-actions">
          <button type="button" onClick={onDismiss}>
            {t("prompt.decline")}
          </button>
          <button type="button" className="primary" onClick={onOpen}>
            {t("app.open_video")}
          </button>
        </div>
      </div>
    </div>
  );
}
