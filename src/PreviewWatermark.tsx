import { useRef } from "react";
import { convertFileSrc } from "./api";
import { startBoxDrag } from "./previewDrag";
import type { WatermarkConfig } from "./types";

interface Props {
  wm: WatermarkConfig;
  onSelect: () => void;
  onChange: (patch: Partial<WatermarkConfig>) => void;
}

const vars = (el: HTMLElement | null, wm: WatermarkConfig) => {
  if (!el) return;
  el.style.setProperty("--wm-x", `${(wm.x * 100).toFixed(3)}%`);
  el.style.setProperty("--wm-y", `${(wm.y * 100).toFixed(3)}%`);
  el.style.setProperty("--wm-w", `${(wm.scale * 100).toFixed(3)}%`);
  el.style.setProperty("--wm-op", String(wm.opacity));
};

export default function PreviewWatermark({ wm, onSelect, onChange }: Props) {
  const rootRef = useRef<HTMLDivElement>(null);
  const drag = (e: React.PointerEvent, mode: "move" | "resize") => {
    onSelect();
    const el = rootRef.current;
    startBoxDrag(
      e,
      { x: wm.x, y: wm.y, w: wm.scale },
      mode,
      (b) => {
        if (el) vars(el, { ...wm, x: b.x, y: b.y, scale: b.w });
      },
      (b) => onChange({ x: b.x, y: b.y, scale: b.w }),
    );
  };
  return (
    <div
      className="preview-watermark"
      ref={(el) => {
        rootRef.current = el;
        vars(el, wm);
      }}
    >
      <img
        alt=""
        src={convertFileSrc(wm.image)}
        onPointerDown={(e) => drag(e, "move")}
        draggable={false}
      />
      <span
        className="preview-watermark-grip"
        onPointerDown={(e) => drag(e, "resize")}
      />
    </div>
  );
}
