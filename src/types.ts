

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

  quality: number;
  container: "mp4" | "mkv";
  fast_copy: boolean;
}

export type ApmKeyProfile = "custom" | "fps" | "moba";

export interface ApmConfig {
  keyboard: boolean;
  mouse: boolean;

  excluded_apps: string[];
  key_profile: ApmKeyProfile;

  keys: string[];
}

export interface MicConfig {
  enabled: boolean;
  device_id: string;
}

export interface DynamicConfig {
  auto: boolean;
}

export interface DepsConfig {
  ffmpeg_prompt: boolean;
}

export interface DynSample {
  t: number;
  d: number;
}

export interface DynamicStatus {
  processed: boolean;
  samples: DynSample[];
}

export interface DynamicProgress {
  done: number;
  total: number;
}

export interface AudioDevice {
  id: string;
  name: string;
}

export type Language = "en" | "ru";

export interface UiConfig {
  language: Language;
}

export interface Config {
  version: number;
  obs: ObsConfig;
  flags: FlagDef[];
  export: ExportConfig;
  apm: ApmConfig;
  mic: MicConfig;
  dynamic: DynamicConfig;
  deps: DepsConfig;
  ui: UiConfig;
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

export interface ApmSample {
  t: number;
  n: number;
}

export interface MicSample {
  t: number;
  l: number;
}

export interface Timeline {
  version: number;
  created: string;
  source: SourceInfo;
  markers: Marker[];
  apm: ApmSample[];
  mic: MicSample[];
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

  hotkeys_backend: string;

  apm_active: boolean;

  apm_actions: number;
  mic_active: boolean;
  mic_level: number;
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

export interface DepsStatus {
  ffmpeg: boolean;
  ffmpeg_path: string | null;
  os: "windows" | "linux" | "other";
  packaging: "appimage" | "other";
  distro: string;
}
