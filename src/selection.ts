export interface Selection {
  clipIds: string[];
  trackIds: string[];
}

export type SelectionTarget = "timeline" | "clips" | "tracks";

export const EMPTY_SELECTION: Selection = { clipIds: [], trackIds: [] };

export function selectionTarget(selection: Selection): SelectionTarget {
  if (selection.clipIds.length > 0) return "clips";
  if (selection.trackIds.length > 0) return "tracks";
  return "timeline";
}

export function selectClips(clipIds: string[]): Selection {
  return { clipIds: [...clipIds], trackIds: [] };
}

export function selectTracks(trackIds: string[]): Selection {
  return { clipIds: [], trackIds: [...trackIds] };
}

export function toggleClip(selection: Selection, clipId: string): Selection {
  const clipIds = selection.clipIds.includes(clipId)
    ? selection.clipIds.filter((id) => id !== clipId)
    : [...selection.clipIds, clipId];
  return { clipIds, trackIds: [] };
}

export function toggleTrack(selection: Selection, trackId: string): Selection {
  const trackIds = selection.trackIds.includes(trackId)
    ? selection.trackIds.filter((id) => id !== trackId)
    : [...selection.trackIds, trackId];
  return { clipIds: [], trackIds };
}
