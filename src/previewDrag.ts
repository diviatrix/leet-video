export interface PreviewBox {
  x: number;
  y: number;
  w: number;
}

const clamp01 = (v: number) => Math.min(1, Math.max(0, v));

export function startBoxDrag(
  e: React.PointerEvent,
  box: PreviewBox,
  mode: "move" | "resize",
  onLive: (b: PreviewBox) => void,
  onCommit: (b: PreviewBox) => void,
): void {
  e.preventDefault();
  e.stopPropagation();
  const el = e.currentTarget as HTMLElement;
  el.setPointerCapture(e.pointerId);
  const moved = (el.closest(".preview-watermark, .preview-item-wrap") as HTMLElement | null) ?? el;
  const host =
    moved.offsetParent instanceof HTMLElement ? moved.offsetParent : moved.parentElement;
  const rect = host?.getBoundingClientRect();
  if (!rect || rect.width <= 0 || rect.height <= 0) return;
  const sx = e.clientX;
  const sy = e.clientY;
  const start = { ...box };
  const apply = (live: boolean) => (ev: Event) => {
    const pe = ev as PointerEvent;
    const dx = (pe.clientX - sx) / rect.width;
    const dy = (pe.clientY - sy) / rect.height;
    const next: PreviewBox =
      mode === "move"
        ? { x: clamp01(start.x + dx), y: clamp01(start.y + dy), w: start.w }
        : { x: start.x, y: start.y, w: Math.min(1, Math.max(0.02, start.w + dx)) };
    if (live) {
      onLive(next);
    } else {
      onCommit(next);
      el.removeEventListener("pointermove", onMove);
      el.removeEventListener("pointerup", onUp);
      el.removeEventListener("pointercancel", onUp);
    }
  };
  const onMove = apply(true);
  const onUp = apply(false);
  el.addEventListener("pointermove", onMove);
  el.addEventListener("pointerup", onUp);
  el.addEventListener("pointercancel", onUp);
}
