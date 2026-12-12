export const startGripDrag = (
  e: React.PointerEvent<HTMLElement>,
  axis: "x" | "y",
  onDelta: (delta: number) => void,
) => {
  e.preventDefault();
  const el = e.currentTarget;
  el.setPointerCapture(e.pointerId);
  const startPos = axis === "x" ? e.clientX : e.clientY;
  const move = (ev: PointerEvent) => {
    onDelta((axis === "x" ? ev.clientX : ev.clientY) - startPos);
  };
  const up = (ev: PointerEvent) => {
    el.releasePointerCapture(ev.pointerId);
    el.removeEventListener("pointermove", move);
    el.removeEventListener("pointerup", up);
    el.removeEventListener("pointercancel", up);
  };
  el.addEventListener("pointermove", move);
  el.addEventListener("pointerup", up);
  el.addEventListener("pointercancel", up);
};
