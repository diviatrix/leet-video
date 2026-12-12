import { useRef } from "react";
import { convertFileSrc } from "./api";
import type { WatermarkConfig } from "./types";

interface Props {
  wm: WatermarkConfig;
  onChange: (patch: Partial<WatermarkConfig>) => void;
}

const vars = (el: HTMLElement | null, wm: WatermarkConfig) => {
  if (!el) return;
  el.style.setProperty("--wm-x", `${(wm.x * 100).toFixed(3)}%`);
  el.style.setProperty("--wm-y", `${(wm.y * 100).toFixed(3)}%`);
  el.style.setProperty("--wm-w", `${(wm.scale * 100).toFixed(3)}%`);
  el.style.setProperty("--wm-op", String(wm.opacity));
};

export default function PreviewWatermark({ wm, onChange }: Props) {
  const rootRef = useRef<HTMLDivElement>(null);
  const drag = useRef<{ mode: "move" | "resize"; px: number; py: number; x: number; y: number; scale: number } | null>(null);

  const onPointerDown = (e: React.PointerEvent, mode: "move" | "resize") => {
    e.preventDefault();
    e.stopPropagation();
    (e.target as HTMLElement).setPointerCapture(e.pointerId);
    drag.current = { mode, px: e.clientX, py: e.clientY, x: wm.x, y: wm.y, scale: wm.scale };
  };
  const onPointerMove = (e: React.PointerEvent) => {
    const d = drag.current;
    const el = rootRef.current;
    if (!d || !el) return;
    const rect = el.parentElement?.getBoundingClientRect();
    if (!rect || rect.width <= 0 || rect.height <= 0) return;
    const dx = (e.clientX - d.px) / rect.width;
    const dy = (e.clientY - d.py) / rect.height;
    if (d.mode === "move") {
      const next = { ...wm, x: Math.min(Math.max(0, d.x + dx), 1), y: Math.min(Math.max(0, d.y + dy), 1) };
      vars(el, next);
    } else {
      const next = { ...wm, scale: Math.min(Math.max(0.02, d.scale + dx), 1) };
      vars(el, next);
    }
  };
  const onPointerUp = (e: React.PointerEvent) => {
    const d = drag.current;
    const el = rootRef.current;
    drag.current = null;
    if (!d || !el) return;
    const rect = el.parentElement?.getBoundingClientRect();
    if (!rect || rect.width <= 0 || rect.height <= 0) return;
    const dx = (e.clientX - d.px) / rect.width;
    const dy = (e.clientY - d.py) / rect.height;
    if (d.mode === "move") {
      onChange({
        x: Math.min(Math.max(0, d.x + dx), 1),
        y: Math.min(Math.max(0, d.y + dy), 1),
      });
    } else {
      onChange({ scale: Math.min(Math.max(0.02, d.scale + dx), 1) });
    }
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
        onPointerDown={(e) => onPointerDown(e, "move")}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        draggable={false}
      />
      <span
        className="preview-watermark-grip"
        onPointerDown={(e) => onPointerDown(e, "resize")}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
      />
    </div>
  );
}
