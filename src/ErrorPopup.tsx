import { useEffect, useState } from "react";
import type { TFn } from "./i18n";
import { onErrors } from "./errors";
import { Button } from "./ui/kit";
import Modal from "./ui/Modal";

export default function ErrorPopup({ t }: { t: TFn }) {
  const [errors, setErrors] = useState<string[]>([]);
  useEffect(() => onErrors((message) => setErrors((cur) => [...cur, message])), []);
  const current = errors[0];
  if (current === undefined) return null;
  return (
    <Modal title={t("app.error_title")} backdropCloses={false} onClose={() => setErrors((cur) => cur.slice(1))}>
      <div className="bad">{current}</div>
      <div className="modal-actions">
        <Button variant="primary" onClick={() => setErrors((cur) => cur.slice(1))}>
          {t("app.error_close")}
        </Button>
      </div>
    </Modal>
  );
}
