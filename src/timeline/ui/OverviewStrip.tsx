import type { PointerEvent as ReactPointerEvent, RefObject } from "react";

interface Props {
  canvasRef: RefObject<HTMLCanvasElement | null>;
  duration: number;
  pxPerSec: number;
  viewStart: number;
  width: number;
  onSeekCenter: (t: number) => void;
}

export default function OverviewStrip({ canvasRef, duration, pxPerSec, viewStart, width, onSeekCenter }: Props) {
  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const frac = (e.clientX - rect.left) / rect.width;
    const t = Math.min(Math.max(0, frac * duration), duration);
    const viewLen = width / pxPerSec;
    void viewLen;
    void viewStart;
    onSeekCenter(t);
  };
  return (
    <div className="tl-overview" onPointerDown={onPointerDown}>
      <canvas ref={canvasRef} />
    </div>
  );
}
