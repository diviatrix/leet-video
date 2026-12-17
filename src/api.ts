import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import type {
  AssetItem,
  AiConfig,
  AiModel,
  AudioDevice,
  ClipExtractAudioDto,
  ClipsFile,
  Clip,
  ClipPatch,
  Config,
  DataProposal,
  DepsStatus,
  DynamicStatus,
  FlagDef,
  FlagSetFile,
  ImportRecord,
  MediaImportDto,
  ProjectDto,
  ProjectFile,
  RenderProgress,
  RenderReport,
  Timeline,
  TrackerStatus,
  TranscriptFile,
  SttModelStatus,
  Highlights,
  TrackStatus,
  TracksFile,
  TrackItem,
  StreamSettingsInfo,
  UpdateInfo,
  UpdateChannel,
  V2Timeline,
  WatermarkJob,
  SubsMode,
  SubsGenerateDto,
  TranscriptDeleteDto,
} from "./types";
export const api = {
  getConfig: () => invoke<Config>("get_config"),
  saveConfig: (config: Config) => invoke<void>("save_config", { config }),
  exportProfile: () => invoke<string | null>("export_profile"),
  importProfile: () => invoke<Config | null>("import_profile"),
  chatOverlayOpen: () => invoke<void>("chat_overlay_open"),
  chatOverlayClose: () => invoke<void>("chat_overlay_close"),
  streamSettings: () => invoke<StreamSettingsInfo>("stream_settings"),
  appVersion: () => invoke<string>("app_version"),
  aiCheck: (settings: AiConfig) => invoke<string>("ai_check", { settings }),
  aiModels: (settings: AiConfig) => invoke<AiModel[]>("ai_models", { settings }),
  transcribe: (video: string, timeline: string, language: string, resume: boolean) =>
    invoke<string>("transcribe", { video, timeline, language, resume }),
  transcribeMedia: (projectDir: string, mediaId: string, language: string, resume: boolean) =>
    invoke<string>("transcribe_media", { projectDir, mediaId, language, resume }),
  transcribeCancel: () => invoke<void>("transcribe_cancel"),
  transcriptEdit: (timeline: string, start: number, text: string) =>
    invoke<void>("transcript_edit", { timeline, start, text }),
  transcriptPatchPhrase: (projectDir: string, dataId: string, segmentId: number, text: string) =>
    invoke<TranscriptFile>("transcript_patch_phrase", { projectDir, dataId, segmentId, text }),
  transcriptDeletePhrase: (
    projectDir: string,
    dataId: string,
    segmentId: number,
    cutVideo: boolean,
  ) =>
    invoke<TranscriptDeleteDto>("transcript_delete_phrase", {
      projectDir,
      dataId,
      segmentId,
      cutVideo,
    }),
  transcriptDeleteSegment: (timeline: string, start: number) =>
    invoke<void>("transcript_delete_segment", { timeline, start }),
  transcriptDelete: (timeline: string) => invoke<void>("transcript_delete", { timeline }),
  highlightsDelete: (video: string, start: number) =>
    invoke<void>("highlights_delete", { video, start }),
  highlightsMove: (video: string, start: number, delta: number) =>
    invoke<void>("highlights_move", { video, start, delta }),
  loadTranscript: (timeline: string) =>
    invoke<TranscriptFile | null>("load_transcript", { timeline }),
  sttModels: () => invoke<SttModelStatus[]>("stt_models"),
  sttModelsDir: () => invoke<string>("stt_models_dir"),
  sttDownload: (id: string) => invoke<string>("stt_download", { id }),
  sttDelete: (id: string) => invoke<void>("stt_delete", { id }),
  pickFile: (kind: "video" | "audio" | "json" | "image") =>
    invoke<string | null>("pick_file", { kind }),
  pickFolder: () => invoke<string | null>("pick_folder"),
  openFolder: (path: string) => invoke<void>("open_folder", { path }),
  importFlags: () => invoke<FlagSetFile | null>("import_flags"),
  exportFlags: (flags: FlagDef[]) => invoke<string | null>("export_flags", { flags }),
  loadProject: (path: string) => invoke<ProjectDto>("load_project", { path }),
  projectCreate: (path: string, name: string) =>
    invoke<ProjectFile>("project_create", { path, name }),
  projectOpenOrCreate: (path: string, name: string) =>
    invoke<ProjectFile>("project_open_or_create", { path, name }),
  projectRename: (path: string, name: string) =>
    invoke<ProjectFile>("project_rename", { path, name }),
  projectOpen: (path: string) => invoke<ProjectFile>("project_open", { path }),
  importMedia: (projectDir: string, source: string) =>
    invoke<MediaImportDto>("import_media", { projectDir, source }),
  importData: (projectDir: string, mediaId: string, path: string) =>
    invoke<ImportRecord>("import_data", { projectDir, mediaId, path, json: null }),
  discoverData: (projectDir: string, mediaId: string) =>
    invoke<DataProposal[]>("discover_data", { projectDir, mediaId }),
  copyToProject: (projectDir: string, importId: string) =>
    invoke<ImportRecord>("copy_to_project", { projectDir, importId }),
  loadImportData: (projectDir: string, id: string) =>
    invoke<unknown>("load_import_data", { projectDir, id }),
  timelineLoad: (projectDir: string) =>
    invoke<V2Timeline | null>("timeline_load", { projectDir }),
  clipCreate: (projectDir: string, importId: string, start: number) =>
    invoke<V2Timeline>("clip_create", { projectDir, importId, start }),
  clipMove: (projectDir: string, clipId: string, start: number) =>
    invoke<V2Timeline>("clip_move", { projectDir, clipId, start }),
  clipSetWindow: (projectDir: string, clipId: string, start: number, inT: number, out: number) =>
    invoke<V2Timeline>("clip_set_window", { projectDir, clipId, start, in: inT, out }),
  clipPatch: (projectDir: string, clipId: string, patch: ClipPatch) =>
    invoke<V2Timeline>("clip_patch", { projectDir, clipId, patch }),
  clipDelete: (projectDir: string, clipId: string) =>
    invoke<V2Timeline>("clip_delete", { projectDir, clipId }),
  clipSplit: (projectDir: string, clipId: string, at: number, suffix: string) =>
    invoke<V2Timeline>("clip_split", { projectDir, clipId, at, suffix }),
  clipRemoveRange: (projectDir: string, start: number, end: number) =>
    invoke<V2Timeline>("clip_remove_range", { projectDir, start, end }),
  subsGenerate: (projectDir: string, clipIds: string[], mode: SubsMode | null) =>
    invoke<SubsGenerateDto>("subs_generate", { projectDir, clipIds, mode }),
  clipExtractAudio: (projectDir: string, clipId: string) =>
    invoke<ClipExtractAudioDto>("clip_extract_audio", { projectDir, clipId }),
  libraryList: () => invoke<AssetItem[]>("library_list"),
  libraryImport: (src: string, projectDir?: string) =>
    invoke<AssetItem>("library_import", { src, projectDir }),
  libraryDelete: (name: string) => invoke<AssetItem[]>("library_delete", { name }),
  loadTimeline: (path: string) => invoke<Timeline | null>("load_timeline_file", { path }),
  saveTimeline: (path: string, timeline: Timeline, knownMarkerIds: string[]) =>
    invoke<Timeline>("save_timeline_file", { path, timeline, knownMarkerIds }),
  saveClips: (path: string, clips: ClipsFile) => invoke<void>("save_clips_file", { path, clips }),
  trackerStatus: () => invoke<TrackerStatus>("tracker_status"),
  hotkeysSupported: () => invoke<boolean>("hotkeys_supported"),
  renderClips: (videoPath: string, clips: Clip[], watermark?: WatermarkJob | null) =>
    invoke<RenderReport>("render_clips", { videoPath, clips, watermark: watermark ?? null }),
  renderFullVideo: (videoPath: string, watermark?: WatermarkJob | null) =>
    invoke<RenderReport>("render_full_video", { videoPath, watermark: watermark ?? null }),
  projectRender: (projectDir: string, outPath: string) =>
    invoke<RenderReport>("project_render", { projectDir, outPath }),
  pickSaveFile: (name: string, ext: string) =>
    invoke<string | null>("pick_save_file", { name, ext }),
  exportProject: (projectDir: string, videoPath: string) =>
    invoke<string | null>("export_project", { projectDir, videoPath }),
  projectSave: (projectDir: string, videoPath: string) =>
    invoke<string>("project_save", { projectDir, videoPath }),
  importProject: () => invoke<string | null>("import_project"),
  cancelRender: () => invoke<void>("cancel_render"),
  getStartupPath: () => invoke<string | null>("get_startup_path"),
  logError: (message: string) => invoke<void>("log_error", { message }),
  depsStatus: () => invoke<DepsStatus>("deps_status"),
  installFfmpeg: () => invoke<string>("install_ffmpeg"),
  audioDevices: () => invoke<AudioDevice[]>("audio_devices"),
  dynamicStatus: (videoPath: string) => invoke<DynamicStatus>("dynamic_status", { videoPath }),
  dynamicProcess: (videoPath: string) => invoke<DynamicStatus>("dynamic_process", { videoPath }),
  dynamicCancel: () => invoke<void>("dynamic_cancel"),
  saveTracks: (projectDir: string, tracks: TracksFile) =>
    invoke<void>("save_tracks_file", { projectDir, tracks }),
  addTrack: (projectDir: string, kind: "video" | "audio", file: string, name: string) =>
    invoke<TracksFile>("add_track", { projectDir, kind, file, name }),
  deleteTrack: (projectDir: string, trackId: string) =>
    invoke<TracksFile>("delete_track", { projectDir, trackId }),
  trackStatus: (projectDir: string, trackId: string) =>
    invoke<TrackStatus>("track_status", { projectDir, trackId }),
  trackProcess: (projectDir: string, trackId: string, mode?: "loudness" | "dynamics") =>
    invoke<TrackStatus>("track_process", { projectDir, trackId, mode: mode ?? null }),
  addOverlayItem: (
    projectDir: string,
    trackId: string,
    kind: "image" | "text" | "audio",
    source: string,
    text: string,
    start: number,
    end: number,
  ) =>
    invoke<TracksFile>("add_overlay_item", {
      projectDir,
      trackId,
      kind,
      source,
      text,
      start,
      end,
    }),
  updateOverlayItem: (projectDir: string, trackId: string, item: TrackItem) =>
    invoke<TracksFile>("update_overlay_item", { projectDir, trackId, item }),
  deleteOverlayItem: (projectDir: string, trackId: string, itemId: string) =>
    invoke<TracksFile>("delete_overlay_item", { projectDir, trackId, itemId }),
  trackCancel: () => invoke<void>("track_cancel"),
  highlightsGenerate: (video: string, timeline: string) =>
    invoke<Highlights>("highlights_generate", { video, timeline }),
  loadHighlights: (video: string) => invoke<Highlights>("load_highlights", { video }),
  highlightsCancel: () => invoke<void>("highlights_cancel"),
  obsControl: (action: "start_record" | "stop_record" | "start_stream" | "stop_stream") =>
    invoke<void>("obs_control", { action }),
  showNotification: (title: string, body: string) =>
    invoke<void>("show_notification", { title, body }),
  updateCheck: () => invoke<UpdateInfo | null>("update_check"),
  updateSetChannel: (channel: UpdateChannel) =>
    invoke<void>("update_set_channel", { channel }),
  updateInstall: (version: string) => invoke<void>("update_install", { version }),
  mcpTimelineSnapshot: (data: string) => invoke<void>("mcp_timeline_snapshot", { data }),
};
export { convertFileSrc };
export type { RenderProgress };
