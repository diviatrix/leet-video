import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, convertFileSrc } from "./api";
import { useTauriEvent } from "./useTauriEvent";
import SidebarTabs from "./SidebarTabs";
import Menu from "./ui/Menu";
import OverlayPanel from "./OverlayPanel";
import PreviewWatermark from "./PreviewWatermark";
import Timeline from "./Timeline";
import TranscriptPanel from "./TranscriptPanel";
import HighlightsPanel from "./HighlightsPanel";
import MarkerList from "./MarkerList";
import ClipQueue from "./ClipQueue";
import LibraryPanel from "./LibraryPanel";
import Settings from "./Settings";
import StreamDialog from "./StreamDialog";
import { usePaneSize } from "./layout/usePaneSize";
import ResizeGrip from "./layout/ResizeGrip";
import { useTogglePrefs } from "./useTogglePrefs";
import { useTrackerStatus } from "./useTrackerStatus";
import FfmpegPrompt from "./FfmpegPrompt";
import RecordPrompt from "./RecordPrompt";
import VideoDynamic from "./VideoDynamic";
import TracksPanel from "./TracksPanel";
import { makeT } from "./i18n";
import { IconIn, IconOut, IconScissors } from "./icons";
import type {
  Clip,
  ClipsFile,
  Config,
  DynSample,
  DynamicProgress,
  Marker,
  ProjectDto,
  RenderProgress,
  RenderReport,
  Timeline as TimelineFile,
  TrackerStatus,
  HighlightItem,
  TrackItem,
  TrackSample,
  TrackStatus,
  TranscriptSegment,
  UpdateInfo,
  WatermarkJob,
} from "./types";
import { basename, fmtHms, stem } from "./time";
const assetAudioDuration = (projectDir: string, name: string): Promise<number> =>
  new Promise((resolve) => {
    const el = new Audio(convertFileSrc(`${projectDir}/assets/${name}`));
    const done = (v: number) => {
      el.onloadedmetadata = null;
      el.onerror = null;
      resolve(v);
    };
    el.onloadedmetadata = () =>
      done(Number.isFinite(el.duration) && el.duration > 0 ? el.duration : 5);
    el.onerror = () => done(5);
  });
const itemVars = (el: HTMLElement | null, item: TrackItem) => {
  if (!el) return;
  el.style.setProperty("--it-x", `${(item.x * 100).toFixed(3)}%`);
  el.style.setProperty("--it-y", `${(item.y * 100).toFixed(3)}%`);
  el.style.setProperty("--it-w", `${(item.w * 100).toFixed(3)}%`);
  el.style.setProperty("--it-op", String(item.opacity));
  el.style.setProperty("--it-size", `${(item.size * 100).toFixed(3)}cqh`);
  el.style.setProperty("--it-color", item.color);
};
export default function App() {
  const videoRef = useRef<HTMLVideoElement>(null);
  const [config, setConfig] = useState<Config | null>(null);
  const [project, setProject] = useState<ProjectDto | null>(null);
  const [videoSrc, setVideoSrc] = useState<string | null>(null);
  const [duration, setDuration] = useState(600);
  const [currentTime, setCurrentTime] = useState(0);
  const [viewStart, setViewStart] = useState(0);
  const [pxPerSec, setPxPerSec] = useState(5);
  const [selectedMarkerId, setSelectedMarkerId] = useState<string | null>(null);
  const [selectedItem, setSelectedItem] = useState<{ trackId: string; itemId: string } | null>(
    null,
  );
  const addOverlayItem = useCallback(
    (
      trackId: string,
      kind: "image" | "text" | "audio",
      source: string,
      text: string,
      start: number,
      end = start + 5,
    ) => {
      const p = projectRef.current;
      if (!p) return;
      void api
        .addOverlayItem(p.project_dir, trackId, kind, source, text, start, end)
        .then((tracks) => {
          setProject((cur) => (cur ? { ...cur, tracks } : cur));
          const track = tracks.tracks.find((tr) => tr.id === trackId);
          const last = track ? track.items[track.items.length - 1] : null;
          if (last) setSelectedItem({ trackId, itemId: last.id });
        })
        .catch((e) => setNotice(String(e)));
    },
    [],
  );
  const changeOverlayItem = useCallback((trackId: string, item: TrackItem) => {
    const p = projectRef.current;
    if (!p) return;
    void api
      .updateOverlayItem(p.project_dir, trackId, item)
      .then((tracks) => setProject((cur) => (cur ? { ...cur, tracks } : cur)))
      .catch((e) => setNotice(String(e)));
  }, []);
  const deleteOverlayItem = useCallback((trackId: string, itemId: string) => {
    const p = projectRef.current;
    if (!p) return;
    void api
      .deleteOverlayItem(p.project_dir, trackId, itemId)
      .then((tracks) => {
        setProject((cur) => (cur ? { ...cur, tracks } : cur));
        setSelectedItem(null);
      })
      .catch((e) => setNotice(String(e)));
  }, []);
  const previewItems = useMemo(() => {
    const out: TrackItem[] = [];
    for (const track of project?.tracks.tracks ?? []) {
      for (const item of track.items ?? []) {
        if (item.kind !== "audio" && currentTime >= item.start && currentTime < item.end) {
          out.push(item);
        }
      }
    }
    return out;
  }, [project, currentTime]);
  const [inPoint, setInPoint] = useState<number | null>(null);
  const [outPoint, setOutPoint] = useState<number | null>(null);
  const [currentFlag, setCurrentFlag] = useState<string>("");
  const { status, setStatus, tracking } = useTrackerStatus();
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [streamDialog, setStreamDialog] = useState(false);
  const [settingsTab, setSettingsTab] = useState<string | undefined>(undefined);
  const [rendering, setRendering] = useState(false);
  const [renderProgress, setRenderProgress] = useState<RenderProgress | null>(null);
  const [renderReport, setRenderReport] = useState<RenderReport | null>(null);
  const [notice, setNoticeRaw] = useState<string | null>(null);
  const trackingNotice = useRef(false);
  const setNotice = (text: string | null, tracking = false) => {
    trackingNotice.current = tracking;
    setNoticeRaw(text);
  };
  const [timelineHeight, setTimelineHeight] = usePaneSize("timelineHeight", 180, { min: 80 });
  const [rightWidth, setRightWidth] = usePaneSize("rightWidth", 420, {
    min: 300,
    cssVar: "--right-w",
  });
  const {
    showFlags,
    setShowFlags,
    showApm,
    setShowApm,
    showMic,
    setShowMic,
    markersLocked,
    setMarkersLocked,
    showDynamic,
    setShowDynamic,
    showHighlights,
    setShowHighlights,
    showTranscript,
    setShowTranscript,
    showClips,
    setShowClips,
  } = useTogglePrefs();
  const [dynSamples, setDynSamples] = useState<DynSample[]>([]);
  const [dynStale, setDynStale] = useState(false);
  const [trackStatuses, setTrackStatuses] = useState<Record<string, TrackStatus>>({});
  const [trackProgress, setTrackProgress] = useState<{
    id: string;
    percent: number;
    stage: string;
  } | null>(null);
  const trackSamples = useMemo(() => {
    const map: Record<string, TrackSample[]> = {};
    for (const [id, status] of Object.entries(trackStatuses)) map[id] = status.samples;
    return map;
  }, [trackStatuses]);
  const [videoPlaying, setVideoPlaying] = useState(false);
  const [highlights, setHighlights] = useState<HighlightItem[]>([]);
  const [highlightsAiUsed, setHighlightsAiUsed] = useState(false);
  const [focusRange, setFocusRange] = useState<{ start: number; end: number; nonce: number } | null>(
    null,
  );
  useEffect(() => {
    const video = project?.video_path;
    if (!video) {
      setHighlights([]);
      return;
    }
    api
      .loadHighlights(video)
      .then((h) => {
        setHighlights(h.items);
        setHighlightsAiUsed(h.aiUsed);
      })
      .catch(() => {
        setHighlights([]);
        setHighlightsAiUsed(false);
      });
  }, [project?.video_path]);
  const [transcriptSegments, setTranscriptSegments] = useState<TranscriptSegment[]>([]);
  useEffect(() => {
    const path = project?.timeline_path;
    if (!path) {
      setTranscriptSegments([]);
      return;
    }
    api
      .loadTranscript(path)
      .then((f) => setTranscriptSegments(f?.segments ?? []))
      .catch(() => setTranscriptSegments([]));
  }, [project?.timeline_path]);
  const [dynProcessing, setDynProcessing] = useState(false);
  const [dynProgress, setDynProgress] = useState<DynamicProgress | null>(null);
  const [dynError, setDynError] = useState<string | null>(null);
  const [dynCancelled, setDynCancelled] = useState(false);
  const [ffmpegPrompt, setFfmpegPrompt] = useState(false);
  const [recordPrompt, setRecordPrompt] = useState<string | null>(null);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const projectRef = useRef<ProjectDto | null>(null);
  projectRef.current = project;
  const configRef = useRef<Config | null>(null);
  configRef.current = config;
  const stateRef = useRef({ currentTime, project, settingsOpen, inPoint, outPoint });
  stateRef.current = { currentTime, project, settingsOpen, inPoint, outPoint };
  const toggleInPoint = useCallback(() => {
    setInPoint((cur) => {
      if (cur !== null) return null;
      const { currentTime: t, outPoint: out } = stateRef.current;
      return out !== null && t > out ? out : t;
    });
  }, []);
  const toggleOutPoint = useCallback(() => {
    setOutPoint((cur) => {
      if (cur !== null) return null;
      const { currentTime: t, inPoint: inP } = stateRef.current;
      return inP !== null && t < inP ? inP : t;
    });
  }, []);
  const markers: Marker[] = project?.timeline?.markers ?? [];
  const clipsFile: ClipsFile = project?.clips ?? { version: 1, clips: [] };
  const t = useMemo(() => makeT(config?.ui.language ?? "en"), [config?.ui.language]);
  const tRef = useRef(t);
  tRef.current = t;
  const flagsMap = useMemo(
    () => new Map((config?.flags ?? []).map((f) => [f.id, f])),
    [config],
  );
  useEffect(() => {
    api.getConfig().then((cfg) => {
      setConfig(cfg);
      setCurrentFlag(cfg.flags[0]?.id ?? "");
    });
    api.trackerStatus().then(setStatus).catch(() => {});
  }, []);
  useTauriEvent<TrackerStatus>("tracker-status", (payload) => {
    setStatus(payload);
    if (!payload.recording && !payload.streaming && trackingNotice.current) {
      setNotice(null);
    }
  });
  useTauriEvent<{ stem: string }>("timeline-updated", (payload) => {
    const p = projectRef.current;
    if (!p || stem(p.video_path ?? p.timeline_path) !== payload.stem) return;
    api
      .loadTimeline(p.timeline_path)
      .then((tl) => {
        if (!tl) return;
        setProject((cur) =>
          cur
            ? {
                ...cur,
                timeline: tl,
                known_marker_ids: tl.markers.map((m) => m.id),
              }
            : cur,
        );
      })
      .catch(() => {});
  });
  useTauriEvent<RenderProgress>("render-progress", setRenderProgress);
  useTauriEvent<DynamicProgress>("dynamic-progress", setDynProgress);
  useTauriEvent<{ id: string; percent: number; stage: string }>("track-progress", setTrackProgress);
  useTauriEvent<{ key: string; args: string[] }>("tracker-notice", ({ key, args }) => {
    setNotice(
      tRef.current(`notice.${key}`, ...args),
      key === "recording_started" || key === "stream_started",
    );
    if (key === "recording_started" || key === "stream_started") {
      void api
        .showNotification(
          tRef.current(
            key === "recording_started" ? "notify.recording_title" : "notify.stream_title",
          ),
          tRef.current("notify.tracking_body"),
        )
        .catch(() => {});
    }
  });
  useTauriEvent<unknown>("app-hidden", () => videoRef.current?.pause());
  useTauriEvent<{ video: string }>("record-finished", (payload) => setRecordPrompt(payload.video));
  const runDynamic = useCallback(async (videoPath: string) => {
    setDynProcessing(true);
    setDynError(null);
    setDynCancelled(false);
    setDynProgress(null);
    try {
      const st = await api.dynamicProcess(videoPath);
      setDynSamples(st.samples);
      setDynStale(false);
    } catch (e) {
      const msg = String(e);
      if (msg.includes("cancelled")) {
        setDynCancelled(true);
      } else {
        setDynError(msg);
      }
    } finally {
      setDynProcessing(false);
    }
  }, []);
  const refreshDynamic = useCallback(
    async (videoPath: string | null) => {
      setDynSamples([]);
      setDynStale(false);
      setDynError(null);
      setDynCancelled(false);
      setDynProgress(null);
      if (!videoPath) return;
      try {
        const st = await api.dynamicStatus(videoPath);
        if (st.processed && !st.stale) {
          setDynSamples(st.samples);
          return;
        }
        if (st.processed) {
          setDynSamples(st.samples);
          setDynStale(true);
        }
        if (configRef.current?.dynamic.auto) {
          await runDynamic(videoPath);
        }
      } catch (e) {
        setDynError(String(e));
      }
    },
    [runDynamic],
  );
  useEffect(() => {
    if (!config) return;
    let alive = true;
    void api
      .depsStatus()
      .then((d) => {
        if (alive && !d.ffmpeg && config.deps.ffmpeg_prompt) setFfmpegPrompt(true);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [config]);
  const declineFfmpegPrompt = () => {
    setFfmpegPrompt(false);
    const cur = configRef.current;
    if (cur) {
      const next: Config = { ...cur, deps: { ...cur.deps, ffmpeg_prompt: false } };
      setConfig(next);
      void api.saveConfig(next).catch(() => {});
    }
  };
  const ffmpegInstalled = (path: string) => {
    setFfmpegPrompt(false);
    setNotice(tRef.current("notice.ffmpeg_installed", path));
  };
  const openProject = useCallback(async (path: string) => {
    try {
      const dto = await api.loadProject(path);
      setProject(dto);
      const statusMap: Record<string, TrackStatus> = {};
      await Promise.all(
        dto.tracks.tracks.map((tr) =>
          api
            .trackStatus(dto.project_dir, tr.id)
            .then((s) => {
              statusMap[tr.id] = s;
            })
            .catch(() => {}),
        ),
      );
      setTrackStatuses(statusMap);
      setTrackProgress(null);
      setSelectedMarkerId(null);
      setInPoint(null);
      setOutPoint(null);
      setRenderReport(null);
      if (dto.video_path) {
        setVideoSrc(convertFileSrc(dto.video_path));
        setDuration(600);
      } else {
        setVideoSrc(null);
        setNotice(t("notice.video_not_found"));
      }
      const maxT = dto.timeline?.markers.reduce((m, x) => Math.max(m, x.t), 0) ?? 0;
      setDuration((d) => Math.max(dto.video_path ? d : 600, maxT * 1.2 || 600));
      void refreshDynamic(dto.video_path);
    } catch (e) {
      setNotice(String(e));
    }
  }, [t, refreshDynamic]);
  const openVideo = useCallback(async () => {
    const path = await api.pickFile("video");
    if (path) await openProject(path);
  }, [openProject]);
  const clearAll = useCallback(() => {
    const video = videoRef.current;
    if (video) {
      video.pause();
      video.removeAttribute("src");
      video.load();
    }
    setVideoSrc(null);
    setProject(null);
    setSelectedMarkerId(null);
    setInPoint(null);
    setOutPoint(null);
    setRenderReport(null);
    setRenderProgress(null);
    setDynSamples([]);
    setDynError(null);
    setDynProgress(null);
    setCurrentTime(0);
    setViewStart(0);
    setDuration(600);
  }, []);
  const obsAction = useCallback(async (action: "start_record" | "stop_record" | "start_stream" | "stop_stream") => {
    try {
      await api.obsControl(action);
    } catch (e) {
      setNotice(String(e));
    }
  }, []);
  const confirmStream = useCallback(async (draft: Config) => {
    await api.saveConfig(draft);
    setConfig(draft);
    await api.obsControl("start_stream");
  }, []);
  useEffect(() => {
    api.updateCheck().then(setUpdateInfo).catch(() => {});
  }, []);
  useEffect(() => {
    api
      .getStartupPath()
      .then((p) => {
        if (p) void openProject(p);
      })
      .catch(() => {});
  }, [openProject]);
  useEffect(() => {
    if (!config) return;
    const root = document.documentElement;
    root.style.setProperty("--track-flags", config.timeline.color_flags);
    root.style.setProperty("--track-apm", config.timeline.color_apm);
    root.style.setProperty("--track-mic", config.timeline.color_mic);
    root.style.setProperty("--track-dyn", config.timeline.color_dyn);
  }, [config]);
  const persistTimeline = useCallback(async (next: TimelineFile) => {
    const p = projectRef.current;
    if (!p) return;
    try {
      const merged = await api.saveTimeline(p.timeline_path, next, p.known_marker_ids);
      setProject((cur) =>
        cur
          ? {
              ...cur,
              timeline: merged,
              known_marker_ids: merged.markers.map((m) => m.id),
            }
          : cur,
      );
    } catch (e) {
      setNotice(String(e));
    }
  }, []);
  const withTimeline = useCallback(
    (fn: (tl: TimelineFile) => TimelineFile) => {
      const p = projectRef.current;
      if (!p) return;
      const base: TimelineFile =
        p.timeline ?? {
          version: 1,
          created: new Date().toISOString(),
          source: {
            kind: "recording",
            video_file: p.video_path ? basename(p.video_path) : null,
            stream_started_at: null,
            recording_started_at: null,
          },
          markers: [],
          apm: [],
          mic: [],
        };
      void persistTimeline(fn(base));
    },
    [persistTimeline],
  );
  const pickPhrase = useCallback((start: number, end: number) => {
    setInPoint(start);
    setOutPoint(end);
    setFocusRange((f) => ({ start, end, nonce: (f?.nonce ?? 0) + 1 }));
    if (videoRef.current) videoRef.current.currentTime = start;
  }, []);
  const addMarker = useCallback(
    (t: number, flagId: string) => {
      if (!flagId) return;
      withTimeline((tl) => ({
        ...tl,
        markers: [
          ...tl.markers,
          {
            id: crypto.randomUUID(),
            t,
            flag: flagId,
            note: "",
            updated: new Date().toISOString(),
          },
        ].sort((a, b) => a.t - b.t),
      }));
    },
    [withTimeline],
  );
  const moveMarker = useCallback(
    (id: string, t: number) => {
      withTimeline((tl) => ({
        ...tl,
        markers: tl.markers
          .map((m) => (m.id === id ? { ...m, t, updated: new Date().toISOString() } : m))
          .sort((a, b) => a.t - b.t),
      }));
    },
    [withTimeline],
  );
  const patchMarker = useCallback(
    (id: string, patch: Partial<Marker>) => {
      withTimeline((tl) => ({
        ...tl,
        markers: tl.markers.map((m) =>
          m.id === id ? { ...m, ...patch, updated: new Date().toISOString() } : m,
        ),
      }));
    },
    [withTimeline],
  );
  const deleteMarker = useCallback(
    (id: string) => {
      withTimeline((tl) => ({ ...tl, markers: tl.markers.filter((m) => m.id !== id) }));
    },
    [withTimeline],
  );
  const persistClips = useCallback(async (clips: Clip[]) => {
    const p = projectRef.current;
    if (!p) return;
    const next: ClipsFile = { version: 1, clips };
    setProject((cur) => (cur ? { ...cur, clips: next } : cur));
    try {
      await api.saveClips(p.clips_path, next);
    } catch (e) {
      setNotice(String(e));
    }
  }, []);
  const moveClip = useCallback(
    (id: string, inT: number, outT: number) => {
      const clips = projectRef.current?.clips?.clips ?? [];
      persistClips(clips.map((c) => (c.id === id ? { ...c, in: inT, out: outT } : c)));
    },
    [persistClips],
  );
  const addClip = useCallback(() => {
    const clips = projectRef.current?.clips?.clips ?? [];
    if (inPoint === null || outPoint === null) {
      setNotice(t("notice.in_out_required"));
      return;
    }
    const inT = inPoint;
    const outT = outPoint;
    if (outT <= inT) {
      setNotice(t("notice.out_before_in"));
      return;
    }
    if (outT - inT < 1) {
      setNotice(t("notice.min_crop"));
      return;
    }
    const clip: Clip = {
      id: crypto.randomUUID(),
      name: `clip_${clips.length + 1}`,
      in: inT,
      out: outT,
      crop: null,
      flag: null,
      audio: { volume: 1, mute: false, replace: null, duck: null },
      enabled: true,
    };
    void persistClips([...clips, clip]);
    setInPoint(null);
    setOutPoint(null);
  }, [currentTime, duration, inPoint, outPoint, persistClips, t]);
  const watermarkJob = useCallback((): WatermarkJob | null => {
    const wm = config?.export.watermark;
    const v = videoRef.current;
    if (!wm?.enabled || !wm.image.trim() || !v || v.videoWidth <= 0) return null;
    return {
      image: wm.image,
      x: Math.round(v.videoWidth * wm.x),
      y: Math.round(v.videoHeight * wm.y),
      w: Math.max(2, Math.round(v.videoWidth * wm.scale)),
      opacity: wm.opacity,
    };
  }, [config?.export.watermark]);
  const startRender = useCallback(async () => {
    const p = projectRef.current;
    if (!p?.video_path) {
      setNotice(t("notice.render_no_video"));
      return;
    }
    const queue = (p.clips?.clips ?? []).filter((c) => c.enabled);
    if (queue.length === 0) {
      setNotice(t("notice.queue_empty"));
      return;
    }
    const deps = await api.depsStatus().catch(() => null);
    if (deps && !deps.ffmpeg) {
      setSettingsTab("deps");
      setSettingsOpen(true);
      setNotice(t("help.ffmpeg_missing"));
      return;
    }
    setRendering(true);
    setRenderReport(null);
    setRenderProgress(null);
    try {
      const report = await api.renderClips(p.video_path, queue, watermarkJob());
      setRenderReport(report);
      if (report.errors.length > 0) {
        setNotice(t("notice.render_errors", report.errors.map(([n]) => n).join(", ")));
      }
    } catch (e) {
      setNotice(String(e));
    } finally {
      setRendering(false);
      setRenderProgress(null);
    }
  }, [t]);
  const startRenderFull = useCallback(async () => {
    const p = projectRef.current;
    if (!p?.video_path) return;
    const deps = await api.depsStatus().catch(() => null);
    if (deps && !deps.ffmpeg) {
      setSettingsTab("deps");
      setSettingsOpen(true);
      setNotice(t("help.ffmpeg_missing"));
      return;
    }
    setRendering(true);
    setRenderReport(null);
    setRenderProgress(null);
    try {
      const report = await api.renderFullVideo(p.video_path, watermarkJob());
      setRenderReport(report);
      if (report.errors.length > 0) {
        setNotice(t("notice.render_errors", report.errors.map(([n]) => n).join(", ")));
      }
    } catch (e) {
      setNotice(String(e));
    } finally {
      setRendering(false);
      setRenderProgress(null);
    }
  }, [t]);
  const exportProjectArchive = useCallback(async () => {
    const p = projectRef.current;
    if (!p?.video_path) return;
    try {
      const path = await api.exportProject(p.project_dir, p.video_path);
      if (path) setNotice(t("notice.project_exported", path));
    } catch (e) {
      setNotice(String(e));
    }
  }, [t]);
  const saveProject = useCallback(async () => {
    const p = projectRef.current;
    if (!p?.video_path) return;
    try {
      const path = await api.projectSave(p.project_dir, p.video_path);
      setNotice(t("notice.project_saved", path));
    } catch (e) {
      setNotice(String(e));
    }
  }, [t]);
  const primaryTrackId = project?.tracks.tracks[0]?.id ?? null;
  const videoAudioStatus = primaryTrackId ? (trackStatuses[primaryTrackId] ?? null) : null;
  const analyzeVideoAudio = useCallback(() => {
    const p = projectRef.current;
    const id = p?.tracks.tracks[0]?.id;
    if (!p || !id) return;
    setTrackProgress({ id, percent: 0, stage: "loudness" });
    api
      .trackProcess(p.project_dir, id, "loudness")
      .then((status) => {
        setTrackProgress(null);
        setTrackStatuses((cur) => ({ ...cur, [id]: status }));
      })
      .catch(() => setTrackProgress(null));
  }, []);
  const autoAudioRef = useRef<string | null>(null);
  useEffect(() => {
    if (config?.timeline.audio_source !== "video") return;
    const id = project?.tracks.tracks[0]?.id;
    if (!id || trackProgress) return;
    const status = trackStatuses[id];
    if (status?.processed && !status.stale) return;
    if (autoAudioRef.current === id) return;
    autoAudioRef.current = id;
    analyzeVideoAudio();
  }, [
    config?.timeline.audio_source,
    project,
    trackStatuses,
    trackProgress,
    analyzeVideoAudio,
  ]);
  const audioLaneSamples = useMemo(() => {
    if (config?.timeline.audio_source !== "video") return project?.timeline?.mic ?? [];
    const status = primaryTrackId ? trackStatuses[primaryTrackId] : undefined;
    return (status?.samples ?? []).map((s) => ({ t: s.t, l: s.v }));
  }, [config?.timeline.audio_source, project, trackStatuses, primaryTrackId]);
  const seek = useCallback((t: number) => {
    const video = videoRef.current;
    if (video) video.currentTime = t;
    setCurrentTime(t);
  }, []);
  const logMedia = useCallback((event: string) => {
    const v = videoRef.current;
    if (!v) return;
    void api.logError(
      `media[${event}]: ${v.videoWidth}x${v.videoHeight} t=${v.currentTime.toFixed(2)} ` +
        `readyState=${v.readyState} networkState=${v.networkState} paused=${v.paused} ` +
        `err=${v.error?.code ?? "-"}`,
    );
  }, []);
  const togglePlay = useCallback(() => {
    const video = videoRef.current;
    if (!video) return;
    if (video.paused) void video.play().catch((e) => void api.logError(`play(): ${String(e)}`));
    else video.pause();
  }, []);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      if (stateRef.current.settingsOpen) return;
      switch (e.code) {
        case "KeyI":
          if (stateRef.current.project) toggleInPoint();
          break;
        case "KeyO":
          if (stateRef.current.project) toggleOutPoint();
          break;
        case "Space":
          e.preventDefault();
          togglePlay();
          break;
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [togglePlay, toggleInPoint, toggleOutPoint]);
  const statusSegments = !config
    ? ["…"]
    : !status
      ? [t("app.tracker_starting")]
      : (
          [
            status.obs_connected ? "OBS ✓" : "OBS ✗",
            status.recording ? t("app.recording", status.session_stem ?? "") : null,
            status.streaming ? t("app.streaming", status.session_stem ?? "") : null,
            status.hotkeys_supported
              ? status.hotkeys_active
                ? t("app.hotkeys_ok", status.hotkeys_backend)
                : t("app.hotkeys_bad")
              : t("app.hotkeys_unavailable"),
            status.apm_active ? t("app.apm_status", status.apm_actions) : null,
            status.markers_written > 0 ? t("app.markers_count", status.markers_written) : null,
          ] as (string | null)[]
        )
          .filter((s): s is string => Boolean(s));
  const renderStatus = (text: string) =>
    text.split(/([✓✗])/).map((part, i) =>
      part === "✓" ? (
        <span key={i} className="mark-ok">
          ✓
        </span>
      ) : part === "✗" ? (
        <span key={i} className="mark-bad">
          ✗
        </span>
      ) : (
        <Fragment key={i}>{part}</Fragment>
      ),
    );
  if (!config) return <div className="boot">{t("app.boot")}</div>;
  return (
    <div className={tracking ? "app tracking" : "app"}>
      <header className="topbar">
        <Menu
          label={t("app.menu")}
          items={[
            { label: t("app.open_video"), onClick: openVideo },
            {
              label: t("app.open_data"),
              onClick: () =>
                void api.pickFile("json").then((p) => {
                  if (p) void openProject(p);
                }),
            },
            {
              label: t("app.import_project"),
              onClick: () =>
                void api.importProject().then((p) => {
                  if (p) void openProject(p);
                }),
            },
            {
              label: t("app.save_project"),
              onClick: () => void saveProject(),
              disabled: !project?.video_path,
            },
            {
              label: t("app.save_project_as"),
              onClick: () => void exportProjectArchive(),
              disabled: !project?.video_path,
            },
            {
              label: t("app.clear"),
              onClick: clearAll,
              disabled: !project && !videoSrc,
            },
          ]}
        />
        <button
          onClick={() => {
            setSettingsTab(undefined);
            setSettingsOpen(true);
          }}
        >
          {t("app.settings")}
        </button>
        <span className="spacer" />
        <button
          className={status?.recording ? "rec" : ""}
          title={t("app.rec_tip")}
          disabled={!status?.obs_connected}
          onClick={() => void obsAction(status?.recording ? "stop_record" : "start_record")}
        >
          {status?.recording ? t("app.stop_rec") : t("app.start_rec")}
        </button>
        <button
          className={status?.streaming ? "rec" : ""}
          title={t("app.stream_tip")}
          disabled={!status?.obs_connected}
          onClick={() => {
            if (status?.streaming) void obsAction("stop_stream");
            else setStreamDialog(true);
          }}
        >
          {status?.streaming ? t("app.stop_stream") : t("app.start_stream")}
        </button>
        <span className="spacer" />
        <span className="status" title={status?.error ?? ""}>
          {statusSegments.map((seg, i) => (
            <Fragment key={i}>
              {i > 0 && " · "}
              {renderStatus(seg)}
            </Fragment>
          ))}
        </span>
      </header>
      {notice && (
        <div className="notice" onClick={() => setNotice(null)}>
          {notice}
        </div>
      )}
      {updateInfo && (
        <button
          type="button"
          className="notice"
          onClick={() => {
            setSettingsTab("help");
            setSettingsOpen(true);
          }}
        >
          {t("notice.update_available", updateInfo.version)}
        </button>
      )}
      <div className="main">
        <div className="left">
          <div className="video-wrap" data-playing={videoPlaying || undefined}>
          <video
            ref={videoRef}
            src={videoSrc ?? undefined}
            preload="auto"
            onLoadedMetadata={(e) => {
              setDuration(e.currentTarget.duration || 600);
              logMedia("loadedmetadata");
            }}
            onPlay={() => setVideoPlaying(true)}
            onPause={() => setVideoPlaying(false)}
            onCanPlay={() => logMedia("canplay")}
            onPlaying={() => logMedia("playing-event")}
            onStalled={() => logMedia("stalled")}
            onWaiting={() => logMedia("waiting")}
            onTimeUpdate={(e) => {
              setCurrentTime(e.currentTarget.currentTime);
            }}
            onError={() => {
              logMedia("error");
              setNotice(t("notice.video_open_failed"));
            }}
            onClick={togglePlay}
          />
          <button
            type="button"
            className="video-play-overlay"
            title={videoPlaying ? t("app.pause") : t("app.play")}
            onClick={togglePlay}
          >
            {videoPlaying ? (
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M6 5h4v14H6zM14 5h4v14h-4z" />
              </svg>
            ) : (
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M8 5v14l11-7z" />
              </svg>
            )}
          </button>
          <div className="preview-overlay">
            {config?.export.watermark.enabled && config.export.watermark.image ? (
              <PreviewWatermark
                wm={config.export.watermark}
                onChange={(patch) => {
                  const next = {
                    ...config,
                    export: {
                      ...config.export,
                      watermark: { ...config.export.watermark, ...patch },
                    },
                  };
                  setConfig(next);
                  void api.saveConfig(next).catch(() => {});
                }}
              />
            ) : null}
            {previewItems.map((item) =>
              item.kind === "text" ? (
                <div
                  key={item.id}
                  className="preview-item preview-text"
                  ref={(el) => itemVars(el, item)}
                >
                  {item.text}
                </div>
              ) : (
                <img
                  key={item.id}
                  className="preview-item"
                  alt=""
                  ref={(el) => itemVars(el, item)}
                  src={
                    project ? convertFileSrc(`${project.project_dir}/${item.source}`) : undefined
                  }
                />
              ),
            )}
          </div>
          </div>
          <ResizeGrip
            orientation="timeline"
            title={t("app.grip_timeline")}
            onDelta={(d) =>
              setTimelineHeight(Math.max(80, Math.min(timelineHeight - d, window.innerHeight * 0.5)))
            }
          />
          <div className="transport">
            <button onClick={togglePlay}>⏯</button>
            <span className="time">{fmtHms(currentTime)}</span>
            <span className="time dim">/ {fmtHms(duration)}</span>
            <span className="spacer" />
            <label>
              {t("app.flag_label")}{" "}
              <select value={currentFlag} onChange={(e) => setCurrentFlag(e.target.value)}>
                {(config?.flags ?? []).map((f) => (
                  <option key={f.id} value={f.id}>
                    {f.emoji} {f.name}
                  </option>
                ))}
              </select>
            </label>
            <button onClick={() => addMarker(currentTime, currentFlag)} disabled={!project}>
              {t("app.flag_button")}
            </button>
            <span className="spacer" />
            <button
              className="icon-btn-lg"
              title={t("app.btn_in_tip")}
              onClick={toggleInPoint}
              disabled={!project}
            >
              <IconIn />
            </button>
            <button
              className="icon-btn-lg"
              title={t("app.btn_out_tip")}
              onClick={toggleOutPoint}
              disabled={!project}
            >
              <IconOut />
            </button>
            <button
              className="icon-btn-lg"
              title={t("app.btn_scissors_tip")}
              onClick={addClip}
              disabled={!project}
            >
              <IconScissors />
            </button>
            <span className="time dim">
              {t("app.in_out", inPoint !== null ? fmtHms(inPoint) : "—", outPoint !== null ? fmtHms(outPoint) : "—")}
            </span>
          </div>
          <div className="timeline-toggles">
            <span className="dim">{t("app.show")}</span>
            <label>
              <input
                type="checkbox"
                checked={showFlags}
                onChange={(e) => setShowFlags(e.target.checked)}
              />
              <span className="track-key" data-track="flags">{t("app.flags")}</span>
            </label>
            <label>
              <input
                type="checkbox"
                checked={showApm}
                onChange={(e) => setShowApm(e.target.checked)}
              />
              <span className="track-key" data-track="apm">{t("app.apm")}</span>
            </label>
            <label>
              <input
                type="checkbox"
                checked={showMic}
                onChange={(e) => setShowMic(e.target.checked)}
              />
              <span className="track-key" data-track="mic">{t("app.mic")}</span>
            </label>
            <label>
              <input
                type="checkbox"
                checked={showDynamic}
                onChange={(e) => setShowDynamic(e.target.checked)}
              />
              <span className="track-key" data-track="dyn">{t("app.dynamic")}</span>
            </label>
            <label>
              <input
                type="checkbox"
                checked={showHighlights}
                onChange={(e) => setShowHighlights(e.target.checked)}
              />
              <span className="track-key" data-track="highlights">{t("app.highlights")}</span>
            </label>
            <label>
              <input
                type="checkbox"
                checked={showTranscript}
                onChange={(e) => setShowTranscript(e.target.checked)}
              />
              <span className="track-key" data-track="transcript">{t("app.transcript")}</span>
            </label>
            <label>
              <input
                type="checkbox"
                checked={showClips}
                onChange={(e) => setShowClips(e.target.checked)}
              />
              <span className="track-key" data-track="clips">{t("app.clips")}</span>
            </label>
            <button
              type="button"
              className={markersLocked ? "icon-btn locked" : "icon-btn"}
              title={markersLocked ? t("app.lock_on") : t("app.lock_off")}
              onClick={() => setMarkersLocked(!markersLocked)}
            >
              {markersLocked ? "🔒" : "🔓"}
            </button>
            <select
              className="heat-style-select"
              title={t("timeline.style")}
              aria-label={t("timeline.style")}
              value={config.timeline.style}
              onChange={(e) => {
                const style = e.target.value as "bars" | "curve" | "filled";
                const next: Config = {
                  ...config,
                  timeline: { ...config.timeline, style },
                };
                setConfig(next);
                void api.saveConfig(next).catch(() => {});
              }}
            >
              <option value="bars">{t("timeline.style_bars")}</option>
              <option value="curve">{t("timeline.style_curve")}</option>
              <option value="filled">{t("timeline.style_filled")}</option>
            </select>
          </div>
          <Timeline
            t={t}
            height={timelineHeight}
            duration={duration}
            currentTime={currentTime}
            viewStart={viewStart}
            pxPerSec={pxPerSec}
            markers={markers}
            clips={clipsFile.clips}
            apm={project?.timeline?.apm ?? []}
            mic={audioLaneSamples}
            dynamic={dynSamples}
            highlights={highlights}
            transcript={transcriptSegments}
            tracks={project?.tracks.tracks ?? []}
            trackSamples={trackSamples}
            showFlags={showFlags}
            showApm={showApm}
            showMic={showMic}
            showDynamic={showDynamic}
            showHighlights={showHighlights}
            showTranscript={showTranscript}
            showClips={showClips}
            markersLocked={markersLocked}
            inPoint={inPoint}
            outPoint={outPoint}
            flags={flagsMap}
            selectedMarkerId={selectedMarkerId}
            onViewChange={(vs, pps) => {
              setViewStart(vs);
              setPxPerSec(pps);
            }}
            onSeek={seek}
            onMarkerMove={moveMarker}
            onClipMove={moveClip}
            onEdgeMove={(which, tt) => {
              if (which === "in") setInPoint(outPoint !== null && tt > outPoint ? outPoint : tt);
              else setOutPoint(inPoint !== null && tt < inPoint ? inPoint : tt);
            }}
            onHighlightMove={(index, start) => {
              const old = highlights[index];
              const vp = project?.video_path;
              if (!old || !vp) return;
              const delta = start - old.start;
              void api
                .highlightsMove(vp, old.start, delta)
                .then(() => api.loadHighlights(vp))
                .then((h) => setHighlights(h.items))
                .catch(() => {});
            }}
            focusRange={focusRange}
            heatStyle={config.timeline.style}
            heatOpacity={Math.max(0, Math.min(100, config.timeline.opacity)) / 100}
            colors={{
              flags: config.timeline.color_flags,
              apm: config.timeline.color_apm,
              mic: config.timeline.color_mic,
              dyn: config.timeline.color_dyn,
            }}
            selectedItemId={selectedItem?.itemId ?? null}
            onSelectItem={(trackId, itemId) => setSelectedItem(itemId ? { trackId, itemId } : null)}
            onAssetDrop={(trackId, kind, name, at) => {
              const p = projectRef.current;
              if (kind === "audio" && p) {
                void assetAudioDuration(p.project_dir, name).then((dur) =>
                  addOverlayItem(trackId, "audio", `assets/${name}`, "", at, at + dur),
                );
              } else {
                addOverlayItem(trackId, "image", `assets/${name}`, "", at);
              }
              seek(at);
            }}
            onFilesDrop={(paths, trackId, at) => {
              const p = projectRef.current;
              if (!p) return;
              let chain = Promise.resolve<string | null>(null);
              for (const src of paths) {
                chain = chain
                  .then(() => api.libraryImport(p.project_dir, src))
                  .then((list) => {
                    const item = list && list.length > 0 ? list[list.length - 1] : null;
                    if (!item) return null;
                    const track = p.tracks.tracks.find((tr) => tr.id === trackId);
                    if (item.kind === "image" && track?.kind === "video") {
                      addOverlayItem(trackId, "image", `assets/${item.name}`, "", at);
                    } else if (item.kind === "audio" && track?.kind === "audio") {
                      void assetAudioDuration(p.project_dir, item.name).then((dur) =>
                        addOverlayItem(trackId, "audio", `assets/${item.name}`, "", at, at + dur),
                      );
                    }
                    return item.name;
                  });
              }
              chain.catch((e) => setNotice(String(e)));
              seek(at);
            }}
            onTrackReorder={(from, to) => {
              const p = projectRef.current;
              if (!p) return;
              const list = [...p.tracks.tracks];
              if (from <= 0 || to <= 0 || from >= list.length || to >= list.length) return;
              const [moved] = list.splice(from, 1);
              list.splice(to, 0, moved);
              const next = { ...p.tracks, tracks: list };
              void api
                .saveTracks(p.project_dir, next)
                .then(() => setProject((cur) => (cur ? { ...cur, tracks: next } : cur)))
                .catch((e) => setNotice(String(e)));
            }}
            onAddTrack={(kind) => {
              const p = projectRef.current;
              if (!p) return;
              const label = kind === "audio" ? t("tracks.audio_track") : t("tracks.video_track");
              const name = `${label} ${p.tracks.tracks.filter((x) => x.kind === kind).length + 1}`;
              void api
                .addTrack(p.project_dir, kind, "", name)
                .then((tracks) => setProject((cur) => (cur ? { ...cur, tracks } : cur)))
                .catch((e) => setNotice(String(e)));
            }}
            onDeleteTrack={(id) => {
              const p = projectRef.current;
              if (!p) return;
              void api
                .deleteTrack(p.project_dir, id)
                .then((tracks) => setProject((cur) => (cur ? { ...cur, tracks } : cur)))
                .catch((e) => setNotice(String(e)));
            }}
            onAddTextItem={(trackId, at) =>
              addOverlayItem(trackId, "text", "", t("overlay.default_text"), at)
            }
            onSelectMarker={setSelectedMarkerId}
          />
        </div>
        <div className="right">
          <ResizeGrip
            orientation="sidebar"
            title={t("app.grip_sidebar")}
            onDelta={(d) => setRightWidth(Math.min(720, Math.max(300, rightWidth - d)))}
          />
          <SidebarTabs
            t={t}
            overlays={
              <OverlayPanel
                t={t}
                config={config}
                onChange={(next) => {
                  setConfig(next);
                  void api.saveConfig(next).catch(() => {});
                }}
              />
            }
            markers={
              <MarkerList
                t={t}
                markers={markers}
                flags={config.flags}
                selectedId={selectedMarkerId}
                onSeek={seek}
                onSelect={setSelectedMarkerId}
                onPatch={patchMarker}
                onDelete={deleteMarker}
                onAdd={() => addMarker(currentTime, currentFlag)}
              />
            }
            dynamics={
              project?.video_path ? (
                <VideoDynamic
                  t={t}
                  samples={dynSamples}
                  processing={dynProcessing}
                  progress={dynProgress}
                  error={dynError}
                  cancelled={dynCancelled}
                  stale={dynStale}
                  dynamic={config.dynamic}
                  onDynamicChange={(dynamic) => {
                    const next: Config = { ...config, dynamic };
                    setConfig(next);
                    void api.saveConfig(next).catch(() => {});
                  }}
                  onProcess={() => void runDynamic(project.video_path!)}
                  onCancel={() => void api.dynamicCancel()}
                />
              ) : (
                <div className="dim pad">{t("sidebar.open_video")}</div>
              )
            }
            tracks={
              project ? (
                <TracksPanel
                  t={t}
                  projectDir={project.project_dir}
                  tracks={project.tracks}
                  statuses={trackStatuses}
                  progress={trackProgress}
                  onTracksChange={(tracks) =>
                    setProject((cur) => (cur ? { ...cur, tracks } : cur))
                  }
                  onStatusChange={(trackId, status) => {
                    setTrackProgress(null);
                    setTrackStatuses((cur) => ({ ...cur, [trackId]: status }));
                  }}
                  selectedItem={selectedItem}
                  onItemChange={changeOverlayItem}
                  onItemDelete={deleteOverlayItem}
                />
              ) : (
                <div className="dim pad">{t("sidebar.open_video")}</div>
              )
            }
            library={
              <LibraryPanel
                t={t}
                projectDir={project?.project_dir ?? null}
                onNotice={setNotice}
              />
            }
            transcript={
              project ? (
                <TranscriptPanel
                  t={t}
                  timelinePath={project.timeline_path}
                  videoPath={project.video_path ?? null}
                  currentTime={currentTime}
                  defaultLanguage={config.stt.language}
                  sttEngine={config.stt.engine}
                  defaultModel={config.stt.model}
                  onModelChange={(model) => {
                    const next: Config = { ...config, stt: { ...config.stt, model } };
                    setConfig(next);
                    void api.saveConfig(next).catch(() => {});
                  }}
                  onPickPhrase={pickPhrase}
                  onSegmentsChange={setTranscriptSegments}
                  onAddPhrases={(phrases) => {
                    const clips = projectRef.current?.clips?.clips ?? [];
                    const added = phrases.map((p, i) => ({
                      id: crypto.randomUUID(),
                      name: `phrase_${clips.length + i + 1}`,
                      in: p.start,
                      out: p.end,
                      crop: null,
                      flag: null,
                      audio: { volume: 1, mute: false, replace: null, duck: null },
                      enabled: true,
                    }));
                    persistClips([...clips, ...added]);
                  }}
                  onDeletePhraseCrops={(phrases) => {
                    const clips = projectRef.current?.clips?.clips ?? [];
                    persistClips(
                      clips.filter(
                        (c) =>
                          !phrases.some(
                            (p) => Math.abs(c.in - p.start) < 0.5 && Math.abs(c.out - p.end) < 0.5,
                          ),
                      ),
                    );
                  }}
                />
              ) : (
                <div className="dim pad">{t("sidebar.open_video")}</div>
              )
            }
            highlights={
              project?.video_path ? (
                <HighlightsPanel
                  t={t}
                  timelinePath={project.timeline_path}
                  videoPath={project.video_path}
                  currentTime={currentTime}
                  items={highlights}
                  aiUsed={highlightsAiUsed}
                  onPickPhrase={pickPhrase}
                  onAddMarker={(tt) => addMarker(tt, currentFlag)}
                  onChanged={(items, aiUsed) => {
                    setHighlights(items);
                    setHighlightsAiUsed(aiUsed);
                  }}
                />
              ) : (
                <div className="dim pad">{t("sidebar.open_video")}</div>
              )
            }
            exporter={
              <ClipQueue
                t={t}
                currentTime={currentTime}
                clips={clipsFile.clips}
                rendering={rendering}
                progress={renderProgress}
                report={renderReport}
                onChange={persistClips}
                onRender={startRender}
                onRenderFull={() => void startRenderFull()}
                onExportProject={() => void exportProjectArchive()}
                onCancel={() => void api.cancelRender()}
              />
            }
          />
        </div>
      </div>
      {settingsOpen && (
        <Settings
          t={t}
          config={config}
          initialTab={settingsTab}
          videoAudio={videoAudioStatus}
          videoAudioBusy={!!primaryTrackId && trackProgress?.id === primaryTrackId}
          onAnalyzeVideoAudio={() => void analyzeVideoAudio()}
          onClose={() => setSettingsOpen(false)}
          onSaved={(saved) => {
            setConfig(saved);
            setCurrentFlag((cur) =>
              saved.flags.some((f) => f.id === cur) ? cur : (saved.flags[0]?.id ?? ""),
            );
          }}
        />
      )}
      {streamDialog && config && (
        <StreamDialog
          t={t}
          config={config}
          onClose={() => setStreamDialog(false)}
          onConfirm={confirmStream}
        />
      )}
      {ffmpegPrompt && (
        <FfmpegPrompt
          t={t}
          onDecline={declineFfmpegPrompt}
          onInstalled={ffmpegInstalled}
        />
      )}
      {recordPrompt && (
        <RecordPrompt
          t={t}
          video={recordPrompt}
          onDismiss={() => setRecordPrompt(null)}
          onOpen={() => {
            const path = recordPrompt;
            setRecordPrompt(null);
            if (path) void openProject(path);
          }}
        />
      )}
    </div>
  );
}
