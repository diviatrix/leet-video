export const TICK_STEPS = [0.1, 0.2, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1800, 3600];
export const DYN_FLOOR = 0.003;

export const rootUnit = () =>
  (parseFloat(getComputedStyle(document.documentElement).fontSize) || 16) / 16;

export interface TimelineLayout {
  rulerH: number;
  lanes: number;
  laneH: number;
  clipBand: number;
  subTop: number;
  hlTop: number;
  clipTop: number;
}

export const timelineLayout = (h: number, u: number, laneCount: number): TimelineLayout => {
  const rulerH = 24 * u;
  const lanes = Math.max(1, laneCount);
  const laneH = Math.max(1, (h - rulerH) / lanes);
  const clipBand = Math.min(Math.max(10 * u, laneH * 0.16), 22 * u);
  const clipTop = rulerH + laneH - clipBand;
  const hlTop = clipTop - clipBand;
  const subTop = hlTop - clipBand;
  return { rulerH, lanes, laneH, clipBand, subTop, hlTop, clipTop };
};

export const laneTop = (lay: TimelineLayout, i: number) => lay.rulerH + i * lay.laneH;
export const laneBottom = (lay: TimelineLayout, i: number) => lay.rulerH + (i + 1) * lay.laneH;
export const itemsBottom = (lay: TimelineLayout, lane: number) =>
  lane === 0 ? lay.subTop : laneBottom(lay, lane);

export const laneAt = (lay: TimelineLayout, y: number): number =>
  Math.floor((y - lay.rulerH) / lay.laneH);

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
