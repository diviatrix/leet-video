import type { Clip, Marker, Track, TrackItem, V2Clip } from "../types";
import type { InfoMark, V2Lane } from "./lanes";
import { bandRowTop, laneAt, timelineLayout, type TimelineLayout } from "./geometry";

export type Drag =
  | { mode: "pan"; startX: number; startView: number }
  | { mode: "marker"; id: string; t: number }
  | { mode: "clip"; id: string; grabT: number; in: number; out: number; delta: number }
  | { mode: "edge"; which: "in" | "out"; t: number }
  | { mode: "hl"; index: number; grabT: number; start: number; end: number; delta: number }
  | { mode: "v2clip"; id: string; grabT: number; start: number; end: number; delta: number }
  | {
      mode: "v2edge";
      id: string;
      which: "start" | "end";
      t: number;
      t0: number;
      start: number;
      end: number;
      in: number;
      out: number;
    }
  | { mode: "scrub" }
  | null;

export interface HitState {
  viewStart: number;
  pxPerSec: number;
  u: number;
  duration: number;
  markers: Marker[];
  clips: Clip[];
  highlights: { start: number; end: number }[];
  tracks: Track[];
  v2lanes: V2Lane[] | null;
  showFlags: boolean;
  showClips: boolean;
  showHighlights: boolean;
  inPoint: number | null;
  outPoint: number | null;
}

export const hitV2Clip = (x: number, y: number, s: HitState, lay: TimelineLayout): V2Clip | null => {
  if (!s.v2lanes) return null;
  const lane = laneAt(lay, y);
  if (lane < 0 || lane >= s.v2lanes.length) return null;
  const clips = s.v2lanes[lane].clips;
  for (let i = clips.length - 1; i >= 0; i--) {
    const clip = clips[i];
    const x1 = (clip.start - s.viewStart) * s.pxPerSec;
    const x2 = (clip.end - s.viewStart) * s.pxPerSec;
    if (x >= x1 && x <= x2) return clip;
  }
  return null;
};

export const hitV2Edge = (
  x: number,
  y: number,
  s: HitState,
  lay: TimelineLayout,
): { clip: V2Clip; which: "start" | "end" } | null => {
  if (!s.v2lanes) return null;
  const lane = laneAt(lay, y);
  if (lane < 0 || lane >= s.v2lanes.length) return null;
  for (const clip of s.v2lanes[lane].clips) {
    const near = (t: number) => Math.abs((t - s.viewStart) * s.pxPerSec - x) < 6;
    if (near(clip.start)) return { clip, which: "start" };
    if (near(clip.end)) return { clip, which: "end" };
  }
  return null;
};

export const hitMarker = (x: number, s: HitState): Marker | null => {
  if (!s.showFlags) return null;
  let best: Marker | null = null;
  let bestDist = 10;
  for (const marker of s.markers) {
    const dist = Math.abs((marker.t - s.viewStart) * s.pxPerSec - x);
    if (dist < bestDist) {
      best = marker;
      bestDist = dist;
    }
  }
  return best;
};

export const hitInfoMark = (
  x: number,
  y: number,
  s: HitState,
  lay: TimelineLayout,
): InfoMark | null => {
  if (!s.v2lanes) return null;
  const lane = laneAt(lay, y);
  if (lane < 0 || lane >= s.v2lanes.length) return null;
  let best: InfoMark | null = null;
  let bestDist = 10;
  for (const m of s.v2lanes[lane].marks) {
    const dist = Math.abs((m.t - s.viewStart) * s.pxPerSec - x);
    if (dist < bestDist) {
      best = m;
      bestDist = dist;
    }
  }
  return best;
};

export const hitClip = (x: number, y: number, s: HitState, lay: TimelineLayout): Clip | null => {
  if (!s.showClips) return null;
  const top = bandRowTop(lay, s.u, 1);
  if (y < top - s.u || y > top + 4 * s.u) return null;
  for (let i = s.clips.length - 1; i >= 0; i--) {
    const clip = s.clips[i];
    const x1 = (clip.in - s.viewStart) * s.pxPerSec;
    const x2 = (clip.out - s.viewStart) * s.pxPerSec;
    if (x >= x1 && x <= x2) return clip;
  }
  return null;
};

export const hitHighlight = (
  x: number,
  y: number,
  s: HitState,
  lay: TimelineLayout,
): number | null => {
  if (!s.showHighlights) return null;
  const top = bandRowTop(lay, s.u, 0);
  if (y < top - s.u || y > top + 4 * s.u) return null;
  for (let i = s.highlights.length - 1; i >= 0; i--) {
    const hl = s.highlights[i];
    const x1 = (hl.start - s.viewStart) * s.pxPerSec;
    const x2 = (hl.end - s.viewStart) * s.pxPerSec;
    if (x >= x1 && x <= x2) return i;
  }
  return null;
};

export const hitItem = (
  x: number,
  y: number,
  s: HitState,
  lay: TimelineLayout,
): { trackId: string; item: TrackItem } | null => {
  const lane = laneAt(lay, y);
  if (lane < 0 || lane >= s.tracks.length) return null;
  const track = s.tracks[lane];
  for (const item of track.items ?? []) {
    const x1 = (item.start - s.viewStart) * s.pxPerSec;
    const x2 = (item.end - s.viewStart) * s.pxPerSec;
    if (x >= x1 && x <= x2) return { trackId: track.id, item };
  }
  return null;
};

export const hitEdge = (x: number, s: HitState): "in" | "out" | null => {
  const near = (t: number | null) =>
    t !== null && Math.abs((t - s.viewStart) * s.pxPerSec - x) < 6;
  if (near(s.inPoint)) return "in";
  if (near(s.outPoint)) return "out";
  return null;
};

export const laneIndexAt = (y: number, h: number, u: number, laneCount: number): number =>
  laneAt(timelineLayout(h, u, laneCount), y);
