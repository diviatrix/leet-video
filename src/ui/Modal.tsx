import type { ReactNode } from "react";
import { Button } from "./kit";

interface Props {
  title: string;
  onClose: () => void;
  children: ReactNode;
  className?: string;
  fill?: boolean;
  closeButton?: boolean;
  closeTitle?: string;
  backdropCloses?: boolean;
}

export default function Modal({
  title,
  onClose,
  children,
  className,
  fill,
  closeButton,
  closeTitle,
  backdropCloses,
}: Props) {
  return (
    <div
      className="modal-backdrop"
      onClick={backdropCloses ? onClose : undefined}
    >
      <div
        className={className ? `modal ${className}` : "modal"}
        data-fill={fill ? "" : undefined}
        onClick={(e) => e.stopPropagation()}
      >
        <h2>{title}</h2>
        {closeButton && (
          <Button className="modal-close" title={closeTitle ?? title} onClick={onClose}>
            ✕
          </Button>
        )}
        {children}
      </div>
    </div>
  );
}
