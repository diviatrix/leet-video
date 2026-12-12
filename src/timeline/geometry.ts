export const TICK_STEPS = [0.1, 0.2, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1800, 3600];
export const DYN_FLOOR = 0.003;

export const rootUnit = () =>
  (parseFloat(getComputedStyle(document.documentElement).fontSize) || 16) / 16;

export interface TimelineLayout {
  rulerH: number;
  clipBand: number;
  clipTop: number;
  mid: number;
  lanes: number;
  laneH: number;
  subsTop: number;
  subsBottom: number;
}

export const timelineLayout = (h: number, u: number, laneCount: number): TimelineLayout => {
  const rulerH = 26 * u;
  const clipBand = 32 * u;
  const mid = h * 0.5;
  const lanes = Math.max(1, laneCount);
  const laneH = (h - mid) / lanes;
  const clipTop = mid + laneH - clipBand - 2;
  return {
    rulerH,
    clipBand,
    clipTop,
    mid,
    lanes,
    laneH,
    subsTop: rulerH,
    subsBottom: mid,
  };
};

export const laneTop = (lay: TimelineLayout, i: number) => lay.mid + i * lay.laneH;
export const laneBottom = (lay: TimelineLayout, i: number) =>
  i === lay.lanes - 1 ? lay.mid + lay.lanes * lay.laneH : lay.mid + (i + 1) * lay.laneH;

export const clampView = (vs: number, pps: number, width: number, duration: number): number => {
  const max = Math.max(0, duration - width / pps);
  return Math.min(Math.max(0, vs), max);
};

export const timeToX = (t: number, viewStart: number, pxPerSec: number) =>
  (t - viewStart) * pxPerSec;

export const xToTime = (x: number, viewStart: number, pxPerSec: number) =>
  viewStart + x / pxPerSec;

export const hexToRgb = (hex: string): string => {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return "255, 255, 255";
  const n = parseInt(m[1], 16);
  return `${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}`;
};
