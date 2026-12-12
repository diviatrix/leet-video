import type { ApmSample, DynSample, MicSample, Track, TrackSample } from "../types";

export type HeatStyle = "bars" | "curve" | "filled";

export interface HeatColors {
  flags: string;
  apm: string;
  mic: string;
  dyn: string;
}

export interface HeatCache {
  pxPerSec: number;
  duration: number;
  colPx: number;
  apmSrc: ApmSample[];
  micSrc: MicSample[];
  dynSrc: DynSample[];
  apm: Float32Array;
  mic: Float32Array;
  dyn: Float32Array;
  peakApm: number;
  peakMic: number;
  peakDyn: number;
}

export interface LaneHeatItem {
  id: string;
  values: Float32Array;
  peak: number;
}

export interface LaneHeatCache {
  pxPerSec: number;
  duration: number;
  colPx: number;
  src: Record<string, TrackSample[]>;
  tracks: Track[];
  items: LaneHeatItem[];
}

export const buildHeat = (
  pxPerSec: number,
  duration: number,
  colPx: number,
  apmSrc: ApmSample[],
  micSrc: MicSample[],
  dynSrc: DynSample[],
): HeatCache => {
  const bucket = colPx / pxPerSec;
  const cols = Math.max(1, Math.ceil(duration / bucket) + 2);
  const apm = new Float32Array(cols);
  const mic = new Float32Array(cols);
  const dyn = new Float32Array(cols);
  let peakApm = 0;
  let peakMic = 0;
  let peakDyn = 0;
  let ai = 0;
  for (let k = 0; k < cols; k++) {
    const ta = k * bucket;
    const tb = ta + bucket;
    while (ai < apmSrc.length && apmSrc[ai].t + 1 <= ta) ai++;
    let weighted = 0;
    for (let j = ai; j < apmSrc.length && apmSrc[j].t < tb; j++) {
      const overlap = Math.min(tb, apmSrc[j].t + 1) - Math.max(ta, apmSrc[j].t);
      if (overlap > 0) weighted += apmSrc[j].n * overlap;
    }
    const av = weighted / bucket;
    apm[k] = av;
    if (av > peakApm) peakApm = av;
  }
  let mi = 0;
  for (let k = 0; k < cols; k++) {
    const ta = k * bucket;
    const tb = ta + bucket;
    while (mi < micSrc.length && micSrc[mi].t + 1 <= ta) mi++;
    let weighted = 0;
    let covered = 0;
    for (let j = mi; j < micSrc.length && micSrc[j].t < tb; j++) {
      const overlap = Math.min(tb, micSrc[j].t + 1) - Math.max(ta, micSrc[j].t);
      if (overlap > 0) {
        weighted += micSrc[j].l * overlap;
        covered += overlap;
      }
    }
    const mv = covered > 0 ? weighted / covered : 0;
    mic[k] = mv;
    if (mv > peakMic) peakMic = mv;
  }
  const spanEnd = (j: number) => (j + 1 < dynSrc.length ? dynSrc[j + 1].t : dynSrc[j].t + 1);
  let di = 0;
  for (let k = 0; k < cols; k++) {
    const ta = k * bucket;
    const tb = ta + bucket;
    while (di < dynSrc.length && spanEnd(di) <= ta) di++;
    let weighted = 0;
    let covered = 0;
    for (let j = di; j < dynSrc.length; j++) {
      const t0 = dynSrc[j].t;
      const t1 = spanEnd(j);
      if (t0 >= tb) break;
      const overlap = Math.min(tb, t1) - Math.max(ta, t0);
      if (overlap > 0) {
        weighted += dynSrc[j].d * overlap;
        covered += overlap;
      }
    }
    const dv = covered > 0 ? weighted / covered : 0;
    dyn[k] = dv;
    if (dv > peakDyn) peakDyn = dv;
  }
  return {
    pxPerSec,
    duration,
    colPx,
    apmSrc,
    micSrc,
    dynSrc,
    apm,
    mic,
    dyn,
    peakApm,
    peakMic,
    peakDyn,
  };
};

export const buildLaneHeat = (
  pxPerSec: number,
  duration: number,
  colPx: number,
  src: TrackSample[],
): { values: Float32Array; peak: number } => {
  const bucket = colPx / pxPerSec;
  const cols = Math.max(1, Math.ceil(duration / bucket) + 2);
  const values = new Float32Array(cols);
  let peak = 0;
  const spanEnd = (j: number) => (j + 1 < src.length ? src[j + 1].t : src[j].t + 1);
  let i = 0;
  for (let k = 0; k < cols; k++) {
    const ta = k * bucket;
    const tb = ta + bucket;
    while (i < src.length && spanEnd(i) <= ta) i++;
    let weighted = 0;
    let covered = 0;
    for (let j = i; j < src.length; j++) {
      const t0 = src[j].t;
      const t1 = spanEnd(j);
      if (t0 >= tb) break;
      const overlap = Math.min(tb, t1) - Math.max(ta, t0);
      if (overlap > 0) {
        weighted += src[j].v * overlap;
        covered += overlap;
      }
    }
    const v = covered > 0 ? weighted / covered : 0;
    values[k] = v;
    if (v > peak) peak = v;
  }
  return { values, peak };
};
