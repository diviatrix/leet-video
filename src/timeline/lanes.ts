import type { Marker, V2Clip, V2Timeline, V2TrackKind } from "../types";

export interface InfoMark {
  t: number;
  flag: string;
  id: string;
  note: string;
}

export interface V2Lane {
  id: string;
  kind: V2TrackKind;
  name: string;
  muted: boolean;
  bound: string | null;
  clips: V2Clip[];
  marks: InfoMark[];
}

export const timelineExtent = (timeline: V2Timeline): number => {
  let max = 0;
  for (const track of timeline.tracks ?? []) {
    for (const clip of track.clips ?? []) max = Math.max(max, clip.end);
  }
  return max;
};

const clipMarks = (clip: V2Clip, markers: Marker[]): InfoMark[] => {
  const from = clip.in ?? null;
  if (from === null) return [];
  return markers.map((m) => ({
    t: Math.min(Math.max(clip.start + (m.t - from), clip.start), clip.end),
    flag: m.flag,
    id: m.id,
    note: m.note,
  }));
};

export const buildV2Lanes = (
  timeline: V2Timeline,
  infoMarkers: Record<string, Marker[]>,
): V2Lane[] => {
  const lanes: V2Lane[] = (timeline.tracks ?? []).map((track) => ({
    id: track.id,
    kind: track.kind,
    name: track.name,
    muted: track.muted ?? false,
    bound: track.bound ?? null,
    clips: track.clips ?? [],
    marks: [],
  }));
  const clips = new Map<string, V2Clip>();
  for (const lane of lanes) for (const clip of lane.clips) clips.set(clip.id, clip);
  for (const lane of lanes) {
    if (lane.kind !== "info" || !lane.bound) continue;
    const clip = clips.get(lane.bound);
    if (clip) lane.marks = clipMarks(clip, infoMarkers[clip.import ?? ""] ?? []);
  }
  const out: V2Lane[] = [];
  for (const lane of lanes) {
    out.push(lane);
    if (lane.kind === "info") continue;
    for (const clip of lane.clips) {
      const markers = clip.import ? (infoMarkers[clip.import] ?? []) : [];
      if (markers.length === 0) continue;
      if (lanes.some((l) => l.kind === "info" && l.bound === clip.id)) continue;
      out.push({
        id: `info:${clip.id}`,
        kind: "info",
        name: clip.name ?? "",
        muted: false,
        bound: clip.id,
        clips: [],
        marks: clipMarks(clip, markers),
      });
    }
  }
  return out;
};
