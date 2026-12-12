import type { PointerEvent as ReactPointerEvent, RefObject } from "react";

interface Props {
  trackRef: RefObject<HTMLDivElement | null>;
  thumbRef: RefObject<HTMLDivElement | null>;
  onGrab: (e: ReactPointerEvent<HTMLDivElement>) => void;
  onMove: (e: ReactPointerEvent<HTMLDivElement>) => void;
  onRelease: () => void;
}

export default function ScrollBar({ trackRef, thumbRef, onGrab, onMove, onRelease }: Props) {
  return (
    <div
      className="tl-scroll"
      ref={trackRef}
      onPointerDown={onGrab}
      onPointerMove={onMove}
      onPointerUp={onRelease}
      onPointerCancel={onRelease}
    >
      <div className="tl-scroll-thumb" ref={thumbRef} />
    </div>
  );
}
