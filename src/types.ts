// Типы фронтенда. Зеркало docs/schema.md (модели st-core) — при изменении
// схем править оба места.

export interface ObsConfig {
  host: string;
  port: number;
  password: string;
}

export interface FlagDef {
  id: string;
  name: string;
  emoji: string;
  hotkey: string;
}

export interface ExportConfig {
  dir: string;
  codec: "h264" | "h265";
  crf: number;
  container: "mp4" | "mkv";
  fast_copy: boolean;
}

export interface Config {
  version: number;
  obs: ObsConfig;
  flags: FlagDef[];
  export: ExportConfig;
}

export type SourceKind = "recording" | "stream";

export interface SourceInfo {
  kind: SourceKind;
  video_file: string | null;
  stream_started_at: string | null;
  recording_started_at: string | null;
}

export interface Marker {
  id: string;
  t: number;
  flag: string;
  note: string;
  updated: string;
}

export interface Timeline {
  version: number;
  created: string;
  source: SourceInfo;
  markers: Marker[];
}

export interface Crop {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Clip {
  id: string;
  name: string;
  in: number;
  out: number;
  crop: Crop | null;
  flag: string | null;
  enabled: boolean;
}

export interface ClipsFile {
  version: number;
  clips: Clip[];
}

export interface ProjectDto {
  video_path: string | null;
  timeline_path: string;
  timeline: Timeline | null;
  clips_path: string;
  clips: ClipsFile | null;
  known_marker_ids: string[];
}

export interface TrackerStatus {
  obs_connected: boolean;
  recording: boolean;
  streaming: boolean;
  session_stem: string | null;
  markers_written: number;
  hotkeys_active: boolean;
  hotkeys_supported: boolean;
  /** "опрос" | "системный портал" | "—" */
  hotkeys_backend: string;
  error: string | null;
}

export interface RenderProgress {
  clip_index: number;
  clip_count: number;
  clip_name: string;
  seconds_done: number;
  duration: number;
}

export interface RenderReport {
  outputs: string[];
  errors: [string, string][];
  cancelled: boolean;
}
