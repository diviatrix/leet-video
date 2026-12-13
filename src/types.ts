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
export interface FlagSetFile {
  version: number;
  flags: FlagDef[];
}
export type SubtitlePosition = "bottom" | "top";
export type AssetKind = "image" | "audio" | "video" | "other";
export interface AssetItem {
  name: string;
  kind: AssetKind;
  size: number;
  path: string;
}
export interface SubtitleConfig {
  enabled: boolean;
  size: number;
  position: SubtitlePosition;
}
export interface ExportConfig {
  dir: string;
  codec: "h264" | "h265";
  quality: number;
  container: "mp4" | "mkv";
  fast_copy: boolean;
  subtitles: SubtitleConfig;
  watermark: WatermarkConfig;
}
export interface WatermarkConfig {
  enabled: boolean;
  image: string;
  x: number;
  y: number;
  scale: number;
  opacity: number;
}
export interface WatermarkJob {
  image: string;
  x: number;
  y: number;
  w: number;
  opacity: number;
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
export type DynamicMode = "keyframes" | "every_nth";
export interface DynamicConfig {
  auto: boolean;
  mode: DynamicMode;
  stride: number;
  matrix_size: number;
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
  stale: boolean;
  samples: DynSample[];
}
export interface DynamicProgress {
  percent: number;
  stage: "frames" | "analyze";
}
export interface AudioDevice {
  id: string;
  name: string;
}
export type Language = "en" | "ru";
export interface UiConfig {
  language: Language;
}
export type CloseBehavior = "hide_to_tray" | "close";
export interface WindowConfig {
  close_behavior: CloseBehavior;
}
export type TimelineStyle = "bars" | "curve" | "filled";
export type AudioSource = "microphone" | "video";
export interface HotkeysConfig {
  chat_overlay: string;
  stream: string;
  record: string;
  both: string;
}
export interface TimelineConfig {
  style: TimelineStyle;
  audio_source: AudioSource;
  opacity: number;
  color_flags: string;
  color_apm: string;
  color_mic: string;
  color_dyn: string;
}
export type AiProvider = "none" | "openai" | "claude" | "openrouter" | "ollama" | "custom";
export interface AiModel {
  id: string;
  name: string | null;
  price_in: string | null;
  price_out: string | null;
  stt: boolean;
}
export interface AiConfig {
  provider: AiProvider;
  base_url: string;
  api_key: string;
  model: string;
  transcribe_model: string;
}
export type SttEngine = "none" | "local" | "ai";

export interface SttConfig {
  engine: SttEngine;
  model: string;
  language: string;
  pause_secs: number;
}

export interface SttModelStatus {
  id: string;
  name: string;
  family: string;
  filename: string;
  size_mb: number;
  downloaded: boolean;
}

export interface DataConfig {
  dir: string;
  same_as_records: boolean;
}

export interface McpConfig {
  enabled: boolean;
  port: number;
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
  window: WindowConfig;
  timeline: TimelineConfig;
  chat: ChatConfig;
  ai: AiConfig;
  stt: SttConfig;
  data: DataConfig;
  update: { channel: UpdateChannel };
  hotkeys: HotkeysConfig;
  mcp: McpConfig;
}
export interface TranscriptSegment {
  start: number;
  end: number;
  text: string;
}

export interface TranscriptFile {
  version: number;
  lang: string;
  transcribed_secs: number;
  finished: boolean;
  segments: TranscriptSegment[];
}
export type SubsMode = "replace" | "append";
export interface TranscriptDeleteDto {
  transcript: TranscriptFile;
  timeline: V2Timeline;
}
export interface SubsGenerateDto {
  timeline: V2Timeline;
  created_track_ids: string[];
  conflicts: string[];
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
export interface ClipDuck {
  level: number;
  window: number;
}
export interface ClipAudio {
  volume: number;
  mute: boolean;
  replace: string | null;
  duck: ClipDuck | null;
}
export interface Clip {
  id: string;
  name: string;
  in: number;
  out: number;
  crop: Crop | null;
  flag: string | null;
  audio: ClipAudio;
  enabled: boolean;
  text?: string;
  import?: string | null;
}
export interface ClipsFile {
  version: number;
  clips: Clip[];
}
export type V2TrackKind = "video" | "audio" | "info";
export type V2ClipKind = "video" | "audio" | "text" | "image";
export interface V2Clip {
  id: string;
  kind: V2ClipKind;
  import?: string | null;
  text?: string | null;
  name?: string | null;
  start: number;
  end: number;
  in?: number | null;
  out?: number | null;
  x?: number | null;
  y?: number | null;
  w?: number | null;
  opacity?: number | null;
  size?: number | null;
  color?: string | null;
  volume?: number | null;
  mute: boolean;
  crop?: Crop | null;
  generated_from?: string | null;
}
export interface V2Track {
  id: string;
  kind: V2TrackKind;
  name: string;
  muted: boolean;
  bound?: string | null;
  clips?: V2Clip[];
}
export interface V2Timeline {
  version: number;
  tracks: V2Track[];
}
export interface ClipPatch {
  name?: string | null;
  text?: string;
  volume?: number;
  mute?: boolean;
  crop?: Crop | null;
}
export interface ClipExtractAudioDto {
  timeline: V2Timeline;
  import: ImportRecord;
}
export type TrackKind = "video" | "audio";
export type ItemKind = "image" | "text" | "audio";
export interface TrackItem {
  id: string;
  kind: ItemKind;
  source: string;
  text: string;
  start: number;
  end: number;
  x: number;
  y: number;
  w: number;
  opacity: number;
  size: number;
  color: string;
  volume: number;
}
export interface Track {
  id: string;
  name: string;
  kind: TrackKind;
  file: string;
  muted: boolean;
  crop: Crop | null;
  items: TrackItem[];
}
export interface TracksFile {
  version: number;
  primary: string;
  tracks: Track[];
}
export interface TrackSample {
  t: number;
  v: number;
}
export type ChatPlatform = "twitch" | "youtube";
export interface ChatConfig {
  enabled: boolean;
  platform: ChatPlatform;
  channel: string;
  x: number;
  y: number;
  w: number;
  h: number;
  opacity: number;
}
export interface StreamSettingsInfo {
  connected: boolean;
  service: string;
  server: string;
  key_set: boolean;
  width: number;
  height: number;
  fps: number;
  error: string | null;
}
export interface ChatMessage {
  platform: string;
  author: string;
  color: string;
  text: string;
}
export interface TrackStatus {
  processed: boolean;
  stale: boolean;
  samples: TrackSample[];
}
export interface ProjectDto {
  video_path: string | null;
  timeline_path: string;
  timeline: Timeline | null;
  clips_path: string;
  clips: ClipsFile | null;
  project_dir: string;
  tracks_path: string;
  tracks: TracksFile;
  known_marker_ids: string[];
}
export type ImportKind =
  | "video"
  | "audio"
  | "image"
  | "tracking"
  | "transcript"
  | "highlights";
export interface ImportRecord {
  id: string;
  kind: ImportKind;
  origin: string;
  snapshot: string | null;
  data: string;
  parent: string | null;
}
export interface ProjectFile {
  version: number;
  name: string;
  imports: ImportRecord[];
}
export interface MediaFile {
  version: number;
  duration: number;
  has_audio: boolean;
}
export interface MediaImportDto {
  import: ImportRecord;
  meta: MediaFile;
}
export interface DataProposal {
  id: string;
  path: string;
  kind: ImportKind;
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

export interface HighlightItem {
  start: number;
  end: number;
  score: number;
  reason: string;
  sources: string[];
}
export interface Highlights {
  aiUsed: boolean;
  items: HighlightItem[];
}
export interface HighlightProgress {
  stage: string;
  done: number;
  total: number;
  percent: number;
}
export type UpdateChannel = "release" | "beta";
export interface UpdateInfo {
  version: string;
  tag: string;
  url: string;
  notes: string;
  published_at: string;
  prerelease: boolean;
}
