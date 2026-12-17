import { reportError } from "./errors";
import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Button, EmptyState, IconButton, Select, TextInput } from "./ui/kit";
import { api, convertFileSrc } from "./api";
import { useTauriEvent } from "./useTauriEvent";
import SidebarTabs from "./SidebarTabs";
import Inspector from "./Inspector";
import ProjectPanel from "./ProjectPanel";
import { findClip, mediaSourcePath, useProject } from "./useProject";
import {
  EMPTY_SELECTION,
  selectClips,
  selectObject,
  selectTracks,
  type Selection,
} from "./selection";
import {
  ClipObject,
  ImportObject,
  MarkerObject,
  QueueClipObject,
  TimelineObject,
  TrackObject,
  WatermarkObject,
} from "./inspect/objects";
import Menu from "./ui/Menu";
import ErrorPopup from "./ErrorPopup";
import PreviewWatermark from "./PreviewWatermark";
import CropOverlay from "./CropOverlay";
import { startBoxDrag } from "./previewDrag";
import Timeline from "./Timeline";
import TranscriptPanel from "./TranscriptPanel";
import HighlightsPanel from "./HighlightsPanel";
import ClipQueue from "./ClipQueue";
import Settings from "./Settings";
import StreamDialog from "./StreamDialog";
import { usePaneSize } from "./layout/usePaneSize";
import ResizeGrip from "./layout/ResizeGrip";
import { timelineExtent } from "./timeline/lanes";
import { useTogglePrefs } from "./useTogglePrefs";
import { useTrackerStatus } from "./useTrackerStatus";
import FfmpegPrompt from "./FfmpegPrompt";
import RecordPrompt from "./RecordPrompt";
import VideoDynamic from "./VideoDynamic";
import { makeT } from "./i18n";
import { IconIn, IconOut, IconScissors, IconTrimEnd, IconTrimStart } from "./icons";
import type {
  Clip,
  ClipPatch,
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
  Track,
  TrackItem,
  TrackSample,
  TrackStatus,
  UpdateInfo,
  V2Clip,
  WatermarkConfig,
  WatermarkJob,
} from "./types";
import { useProjectMedia } from "./useProjectMedia";
import { RequestSequence } from "./requestSequence.mjs";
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
const previewTextVars = (
  el: HTMLElement | null,
  x: number,
  y: number,
  w: number,
  opacity: number,
  size: number,
  color: string,
) => {
  if (!el) return;
  el.style.setProperty("--it-x", `${(x * 100).toFixed(3)}%`);
  el.style.setProperty("--it-y", `${(y * 100).toFixed(3)}%`);
  el.style.setProperty("--it-w", `${(w * 100).toFixed(3)}%`);
  el.style.setProperty("--it-op", String(opacity));
  el.style.setProperty("--it-size", `${(size * 100).toFixed(3)}cqh`);
  el.style.setProperty("--it-color", color);
};
const itemVars = (el: HTMLElement | null, item: TrackItem) =>
  previewTextVars(el, item.x, item.y, item.w, item.opacity, item.size, item.color);
const clipTextVars = (el: HTMLElement | null, clip: V2Clip) =>
  previewTextVars(
    el,
    clip.x ?? 0.05,
    clip.y ?? 0.05,
    clip.w ?? 0.3,
    clip.opacity ?? 1,
    clip.size ?? 0.08,
    clip.color ?? "#ffffff",
  );
export default function App() {
  const videoRef = useRef<HTMLVideoElement>(null);
  const razorRef = useRef<() => void>(() => {});
  const [config, setConfig] = useState<Config | null>(null);
  const [project, setProject] = useState<ProjectDto | null>(null);
  const [videoSrc, setVideoSrc] = useState<string | null>(null);
  const [duration, setDuration] = useState(600);
  const [currentTime, setCurrentTime] = useState(0);
  const [viewStart, setViewStart] = useState(0);
  const [pxPerSec, setPxPerSec] = useState(5);
  const [selectedMarkerId, setSelectedMarkerId] = useState<string | null>(null);
  const [selection, setSelection] = useState<Selection>(EMPTY_SELECTION);
  const projectApi = useProject();
  const [selectedItem, setSelectedItem] = useState<{ trackId: string; itemId: string } | null>(
    null,
  );
  const [cropClipId, setCropClipId] = useState<string | null>(null);
  const cropClip = findClip(projectApi.timeline, cropClipId);
  const cropImport = cropClip?.import
    ? (projectApi.project?.file.imports.find((i) => i.id === cropClip.import) ?? null)
    : null;
  const cropMediaPath = cropImport
    ? mediaSourcePath(cropImport, projectApi.project?.dir ?? "")
    : null;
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
        .catch(reportError);
    },
    [],
  );
  const changeOverlayItem = useCallback((trackId: string, item: TrackItem) => {
    const p = projectRef.current;
    if (!p) return;
    void api
      .updateOverlayItem(p.project_dir, trackId, item)
      .then((tracks) => setProject((cur) => (cur ? { ...cur, tracks } : cur)))
      .catch(reportError);
  }, []);
  const placeAsset = useCallback(
    (trackId: string, kind: string, name: string, at: number) => {
      const p = projectRef.current;
      if (!p) return;
      const track = p.tracks.tracks.find((tr) => tr.id === trackId);
      if (kind === "image" && track?.kind === "video") {
        addOverlayItem(trackId, "image", `assets/${name}`, "", at);
      } else if (kind === "audio" && track?.kind === "audio") {
        void assetAudioDuration(p.project_dir, name).then((dur) =>
          addOverlayItem(trackId, "audio", `assets/${name}`, "", at, at + dur),
        );
      } else if (kind === "video" && track?.kind === "video") {
        const next = {
          ...p.tracks,
          tracks: p.tracks.tracks.map((tr) =>
            tr.id === trackId ? { ...tr, file: `assets/${name}` } : tr,
          ),
        };
        void api
          .saveTracks(p.project_dir, next)
          .then(() => setProject((cur) => (cur ? { ...cur, tracks: next } : cur)))
          .catch(reportError);
      }
    },
    [addOverlayItem],
  );
  const previewItems = useMemo(() => {
    const out: { trackId: string; item: TrackItem }[] = [];
    for (const track of [...(project?.tracks.tracks ?? [])].reverse()) {
      for (const item of track.items ?? []) {
        if (item.kind !== "audio" && currentTime >= item.start && currentTime < item.end) {
          out.push({ trackId: track.id, item });
        }
      }
    }
    return out;
  }, [project, currentTime]);
  const previewTextClips = useMemo(() => {
    const out: V2Clip[] = [];
    for (const track of [...(projectApi.timeline?.tracks ?? [])].reverse()) {
      for (const clip of track.clips ?? []) {
        if (clip.kind === "text" && currentTime >= clip.start && currentTime < clip.end) {
          out.push(clip);
        }
      }
    }
    return out;
  }, [projectApi.timeline, currentTime]);
  const primaryTrackId = project?.tracks.primary ?? null;
  const clipAtPlayhead = (project?.clips?.clips ?? []).some(
    (c) => currentTime > c.in && currentTime < c.out,
  );
  const splitClipAtPlayhead = useMemo(() => {
    const clip = findClip(projectApi.timeline, selection.clipIds[0] ?? null);
    return clip && currentTime > clip.start + 0.1 && currentTime < clip.end - 0.1
      ? clip
      : null;
  }, [projectApi.timeline, selection.clipIds, currentTime]);
  const previewLayers = useMemo(() => {
    const list = (project?.tracks.tracks ?? []).filter(
      (tr) => tr.kind === "video" && !tr.muted && tr.file.trim() !== "" && tr.id !== primaryTrackId,
    );
    return [...list].reverse();
  }, [project, primaryTrackId]);
  const layerVars = (el: HTMLVideoElement | null, tr: Track) => {
    const clip = el?.parentElement;
    if (!el || !clip) return;
    const main = videoRef.current;
    const sw = main?.videoWidth || 1920;
    const sh = main?.videoHeight || 1080;
    const lw = el.videoWidth || sw;
    const lh = el.videoHeight || sh;
    const c = tr.crop;
    if (c && c.w > 0 && c.h > 0) {
      clip.style.setProperty("--ly-x", `${((c.x / sw) * 100).toFixed(3)}%`);
      clip.style.setProperty("--ly-y", `${((c.y / sh) * 100).toFixed(3)}%`);
      clip.style.setProperty("--ly-w", `${((c.w / sw) * 100).toFixed(3)}%`);
      clip.style.setProperty("--ly-h", `${((c.h / sh) * 100).toFixed(3)}%`);
      el.style.setProperty("--ly-ox", `${((-c.x / c.w) * 100).toFixed(3)}%`);
      el.style.setProperty("--ly-oy", `${((-c.y / c.h) * 100).toFixed(3)}%`);
      el.style.setProperty("--ly-iw", `${((lw / c.w) * 100).toFixed(3)}%`);
      el.style.setProperty("--ly-ih", `${((lh / c.h) * 100).toFixed(3)}%`);
    } else {
      clip.style.setProperty("--ly-x", "0%");
      clip.style.setProperty("--ly-y", "0%");
      clip.style.setProperty("--ly-w", "100%");
      clip.style.setProperty("--ly-h", "100%");
      el.style.setProperty("--ly-ox", "0%");
      el.style.setProperty("--ly-oy", "0%");
      el.style.setProperty("--ly-iw", "100%");
      el.style.setProperty("--ly-ih", "100%");
    }
  };
  const layerEls = useRef<Record<string, HTMLVideoElement | null>>({});
  useEffect(() => {
    const main = videoRef.current;
    if (!main) return;
    for (const tr of previewLayers) {
      const v = layerEls.current[tr.id];
      if (!v) continue;
      if (Math.abs(v.currentTime - main.currentTime) > 0.3) v.currentTime = main.currentTime;
      if (!main.paused && !main.ended) void v.play().catch(reportError);
      else v.pause();
    }
  }, [previewLayers, currentTime]);
  const v2Clips = useMemo(() => {
    const out: { clip: V2Clip; src: string }[] = [];
    const imports = projectApi.project?.file.imports ?? [];
    const projectDir = projectApi.project?.dir ?? "";
    for (const track of [...(projectApi.timeline?.tracks ?? [])].reverse()) {
      if (track.kind !== "video" || track.muted) continue;
      for (const clip of [...(track.clips ?? [])].sort((a, b) => a.start - b.start)) {
        if (clip.kind !== "video" && clip.kind !== "image") continue;
        if (currentTime < clip.start || currentTime >= clip.end) continue;
        const record = clip.import ? (imports.find((i) => i.id === clip.import) ?? null) : null;
        if (!record) continue;
        out.push({ clip, src: convertFileSrc(mediaSourcePath(record, projectDir)) });
      }
    }
    return out;
  }, [projectApi.project, projectApi.timeline, currentTime]);
  const v2Mode = (projectApi.timeline?.tracks ?? []).some((track) =>
    (track.clips ?? []).some((clip) => clip.kind === "video" || clip.kind === "image"),
  );
  const v2ModeRef = useRef(v2Mode);
  v2ModeRef.current = v2Mode;
  const v2Playback = useMemo(() => {
    for (let i = v2Clips.length - 1; i >= 0; i -= 1) {
      if (v2Clips[i].clip.kind === "video") return v2Clips[i];
    }
    return null;
  }, [v2Clips]);
  const v2PlaybackRef = useRef(v2Playback);
  v2PlaybackRef.current = v2Playback;
  const v2PlaybackKey = v2Playback
    ? `${v2Playback.clip.id}:${v2Playback.clip.start}:${v2Playback.clip.in ?? 0}`
    : "";
  const [masterSrc, setMasterSrc] = useState<string | null>(null);
  const masterMapRef = useRef<{ start: number; in: number } | null>(null);
  useEffect(() => {
    const entry = v2PlaybackRef.current;
    if (!entry) return;
    masterMapRef.current = { start: entry.clip.start, in: entry.clip.in ?? 0 };
    setMasterSrc((cur) => (cur === entry.src ? cur : entry.src));
  }, [v2PlaybackKey]);
  useEffect(() => {
    const el = videoRef.current;
    if (!el) return;
    const clip = v2PlaybackRef.current?.clip ?? null;
    if (!v2ModeRef.current) {
      el.volume = 1;
      el.muted = false;
      return;
    }
    el.volume = clip?.volume ?? 1;
    el.muted = !clip || !!clip.mute;
  }, [v2PlaybackKey, v2Mode]);
  const v2Els = useRef<Record<string, HTMLVideoElement | HTMLImageElement | null>>({});
  const v2ClipVars = (el: HTMLVideoElement | HTMLImageElement | null, clip: V2Clip) => {
    const wrap = el?.parentElement;
    if (!el || !wrap) return;
    const main = videoRef.current;
    const sw = main?.videoWidth || 1920;
    const sh = main?.videoHeight || 1080;
    const lw = (el as HTMLVideoElement).videoWidth || (el as HTMLImageElement).naturalWidth || sw;
    const lh = (el as HTMLVideoElement).videoHeight || (el as HTMLImageElement).naturalHeight || sh;
    const crop = clip.crop ?? null;
    const regionW = crop && crop.w > 0 ? crop.w : lw;
    const regionH = crop && crop.h > 0 ? crop.h : lh;
    if (crop && crop.w > 0 && crop.h > 0) {
      el.style.setProperty("--ly-ox", `${((-crop.x / crop.w) * 100).toFixed(3)}%`);
      el.style.setProperty("--ly-oy", `${((-crop.y / crop.h) * 100).toFixed(3)}%`);
    } else {
      el.style.setProperty("--ly-ox", "0%");
      el.style.setProperty("--ly-oy", "0%");
    }
    el.style.setProperty("--ly-iw", `${((lw / regionW) * 100).toFixed(3)}%`);
    el.style.setProperty("--ly-ih", `${((lh / regionH) * 100).toFixed(3)}%`);
    if (clip.kind === "image") {
      const w = clip.w ?? 1;
      wrap.style.setProperty("--ly-x", `${((clip.x ?? 0) * 100).toFixed(3)}%`);
      wrap.style.setProperty("--ly-y", `${((clip.y ?? 0) * 100).toFixed(3)}%`);
      wrap.style.setProperty("--ly-w", `${(w * 100).toFixed(3)}%`);
      wrap.style.setProperty(
        "--ly-h",
        `${(((w * sw * regionH) / regionW / sh) * 100).toFixed(3)}%`,
      );
      wrap.style.setProperty("--it-op", String(clip.opacity ?? 1));
    } else if (crop && crop.w > 0 && crop.h > 0) {
      wrap.style.setProperty("--ly-x", `${((clip.x ?? 0) * 100).toFixed(3)}%`);
      wrap.style.setProperty("--ly-y", `${((clip.y ?? 0) * 100).toFixed(3)}%`);
      wrap.style.setProperty("--ly-w", `${((regionW / sw) * 100).toFixed(3)}%`);
      wrap.style.setProperty("--ly-h", `${((regionH / sh) * 100).toFixed(3)}%`);
    } else {
      wrap.style.setProperty("--ly-x", "0%");
      wrap.style.setProperty("--ly-y", "0%");
      wrap.style.setProperty("--ly-w", "100%");
      wrap.style.setProperty("--ly-h", "100%");
    }
  };
  useEffect(() => {
    const main = videoRef.current;
    if (!main) return;
    for (const { clip } of v2Clips) {
      if (clip.kind !== "video") continue;
      const v = v2Els.current[clip.id] as HTMLVideoElement | null;
      if (!v) continue;
      const target = (clip.in ?? 0) + (currentTime - clip.start);
      if (Math.abs(v.currentTime - target) > 0.3) v.currentTime = Math.max(0.001, target);
      if (!main.paused && !main.ended) void v.play().catch(reportError);
      else v.pause();
    }
  }, [v2Clips, currentTime]);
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
  const {
    highlights,
    highlightsAiUsed,
    transcriptSegments,
    setHighlights,
    setHighlightsAiUsed,
    setTranscriptSegments,
  } = useProjectMedia(project?.video_path ?? null, project?.timeline_path ?? null);
  const [focusRange, setFocusRange] = useState<{ start: number; end: number; nonce: number } | null>(
    null,
  );
  const [dynProcessing, setDynProcessing] = useState(false);
  const [dynProgress, setDynProgress] = useState<DynamicProgress | null>(null);
  const [dynError, setDynError] = useState<string | null>(null);
  const [dynCancelled, setDynCancelled] = useState(false);
  const dynamicRequests = useRef(new RequestSequence());
  const [ffmpegPrompt, setFfmpegPrompt] = useState(false);
  const [recordPrompt, setRecordPrompt] = useState<string | null>(null);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const projectRef = useRef<ProjectDto | null>(null);
  projectRef.current = project;
  const openRequests = useRef(new RequestSequence());
  const configRef = useRef<Config | null>(null);
  configRef.current = config;
  const projectApiRef = useRef(projectApi);
  projectApiRef.current = projectApi;
  const patchClipIntent = useCallback((clipId: string, patch: ClipPatch) => {
    void projectApiRef.current.patchClip(clipId, patch).catch(reportError);
  }, []);
  const setClipWindowIntent = useCallback(
    (clipId: string, start: number, inT: number, outT: number) => {
      void projectApiRef.current.setClipWindow(clipId, start, inT, outT).catch(reportError);
    },
    [],
  );
  const cropClipIntent = useCallback((clipId: string) => setCropClipId(clipId), []);
  const patchWatermarkIntent = useCallback((patch: Partial<WatermarkConfig>) => {
    const cur = configRef.current;
    if (!cur) return;
    const next = {
      ...cur,
      export: { ...cur.export, watermark: { ...cur.export.watermark, ...patch } },
    };
    setConfig(next);
    void api.saveConfig(next).catch(reportError);
  }, []);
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
    api.trackerStatus().then(setStatus).catch(reportError);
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
      .catch(reportError);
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
        .catch(reportError);
    }
  });
  useTauriEvent<unknown>("app-hidden", () => videoRef.current?.pause());
  useTauriEvent<{ video: string }>("record-finished", (payload) => setRecordPrompt(payload.video));
  const runDynamic = useCallback(async (videoPath: string) => {
    dynamicRequests.current.invalidate();
    setDynProcessing(true);
    setDynError(null);
    setDynCancelled(false);
    setDynProgress(null);
    await api
      .dynamicProcess(videoPath)
      .then((st) => {
        setDynSamples(st.samples);
        setDynStale(false);
      })
      .catch((e) => {
        const msg = String(e);
        if (msg.includes("cancelled")) {
          setDynCancelled(true);
        } else {
          setDynError(msg);
          reportError(e);
        }
      })
      .finally(() => {
        setDynProcessing(false);
      });
  }, []);
  const refreshDynamic = useCallback(
    async (videoPath: string | null) => {
      const request = dynamicRequests.current.begin();
      setDynSamples([]);
      setDynStale(false);
      setDynError(null);
      setDynCancelled(false);
      setDynProgress(null);
      if (!videoPath) return;
      await api
        .dynamicStatus(videoPath)
        .then(async (st) => {
          if (!dynamicRequests.current.current(request)) return;
          if (st.samples.length > 0) {
            setDynSamples(st.samples);
            setDynStale(st.stale);
            return;
          }
          if (configRef.current?.dynamic.auto) {
            await runDynamic(videoPath);
          }
        })
        .catch((e) => {
          if (!dynamicRequests.current.current(request)) return;
          setDynError(String(e));
          reportError(e);
        });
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
      .catch(reportError);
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
      void api.saveConfig(next).catch(reportError);
    }
  };
  const ffmpegInstalled = (path: string) => {
    setFfmpegPrompt(false);
    setNotice(tRef.current("notice.ffmpeg_installed", path));
  };
  const openProject = useCallback(async (path: string) => {
    const request = openRequests.current.begin();
    await api
      .loadProject(path)
      .then(async (dto) => {
      if (!openRequests.current.current(request)) return;
      setProject(dto);
      setVideoPlaying(false);
      setTrackStatuses({});
      if (dto.video_path) {
        setVideoSrc(convertFileSrc(dto.video_path));
        setDuration(600);
      } else {
        setVideoSrc(null);
        setNotice(t("notice.video_not_found"));
      }
      const statusMap: Record<string, TrackStatus> = {};
      await Promise.all(
        dto.tracks.tracks.map((tr) =>
          api
            .trackStatus(dto.project_dir, tr.id)
            .then((s) => {
              statusMap[tr.id] = s;
            })
            .catch(reportError),
        ),
      );
      if (!openRequests.current.current(request)) return;
      setTrackStatuses(statusMap);
      setTrackProgress(null);
      setSelectedMarkerId(null);
      setSelection(selectObject(timelineObject()));
      setInPoint(null);
      setOutPoint(null);
      setRenderReport(null);
      const maxT = dto.timeline?.markers.reduce((m, x) => Math.max(m, x.t), 0) ?? 0;
      setDuration((d) => Math.max(dto.video_path ? d : 600, maxT * 1.2 || 600));
        if (dto.video_path) {
          void projectApiRef.current
            .openForVideo(dto.project_dir, dto.video_path, stem(dto.video_path))
            .catch(reportError);
        }
        void refreshDynamic(dto.video_path);
      })
      .catch((e) => {
        setNotice(String(e));
        reportError(e);
      });
  }, [t, refreshDynamic]);
  useTauriEvent<string>("mcp://project-open", (path) => {
    if (path) void openProject(path);
  });
  useTauriEvent<string>("mcp://state-changed", (dir) => {
    const p = projectRef.current;
    if (p && p.project_dir === dir && p.video_path) void openProject(p.video_path);
    const v2 = projectApi.project;
    if (!v2 || v2.dir === dir) void projectApi.open(dir).catch(reportError);
  });
  const openVideo = useCallback(async () => {
    const path = await api.pickFile("video");
    if (path) await openProject(path);
  }, [openProject]);
  const clearAll = useCallback(() => {
    openRequests.current.invalidate();
    projectApi.close();
    const video = videoRef.current;
    if (video) {
      video.pause();
      video.removeAttribute("src");
      video.load();
    }
    setVideoSrc(null);
    setProject(null);
    setSelectedMarkerId(null);
    setSelection(selectObject(timelineObject()));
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
  }, [projectApi.close]);
  const obsAction = useCallback(async (action: "start_record" | "stop_record" | "start_stream" | "stop_stream") => {
    await api.obsControl(action).catch((e) => {
      setNotice(String(e));
      reportError(e);
    });
  }, []);
  const confirmStream = useCallback(async (draft: Config) => {
    await api.saveConfig(draft);
    setConfig(draft);
    await api.obsControl("start_stream");
  }, []);
  useEffect(() => {
    api.updateCheck().then(setUpdateInfo).catch(reportError);
  }, []);
  useEffect(() => {
    api
      .getStartupPath()
      .then((p) => {
        if (p) void openProject(p);
      })
      .catch(reportError);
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
    await api
      .saveTimeline(p.timeline_path, next, p.known_marker_ids)
      .then((merged) => {
        setProject((cur) =>
          cur
            ? {
                ...cur,
                timeline: merged,
                known_marker_ids: merged.markers.map((m) => m.id),
              }
            : cur,
        );
      })
      .catch((e) => {
        setNotice(String(e));
        reportError(e);
      });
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
  const persistClips = useCallback(async (clips: Clip[]) => {
    const p = projectRef.current;
    if (!p) return;
    const next: ClipsFile = { version: 1, clips };
    setProject((cur) => (cur ? { ...cur, clips: next } : cur));
    await api.saveClips(p.clips_path, next).catch((e) => {
      setNotice(String(e));
      reportError(e);
    });
  }, []);
  const timelineObject = () =>
    new TimelineObject(
      () => ({
        t: tRef.current,
        name: projectApiRef.current.project?.file.name ?? "",
        counts: {
          tracks: projectApiRef.current.timeline?.tracks.length ?? 0,
          clips: (projectApiRef.current.timeline?.tracks ?? []).reduce(
            (n, tr) => n + (tr.clips?.length ?? 0),
            0,
          ),
          markers: Object.values(projectApiRef.current.infoMarkers).reduce(
            (n, ms) => n + ms.length,
            projectRef.current?.timeline?.markers.length ?? 0,
          ),
          imports: projectApiRef.current.project?.file.imports.length ?? 0,
        },
        watermark: configRef.current?.export.watermark ?? null,
      }),
      {
        onChange: patchWatermarkIntent,
        onEdit: () => setSelection(selectObject(watermarkObject())),
      },
    );
  const clipObject = (id: string) =>
    new ClipObject(
      id,
      () => ({
        t: tRef.current,
        v2: findClip(projectApiRef.current.timeline, id),
        v1: projectRef.current?.clips?.clips.find((c) => c.id === id) ?? null,
        project: projectApiRef.current.project,
      }),
      { patch: patchClipIntent, setWindow: setClipWindowIntent, crop: cropClipIntent },
    );
  const trackObject = (id: string) =>
    new TrackObject(id, () => ({
      t: tRef.current,
      track:
        (projectApiRef.current.timeline?.tracks ?? []).find((tr) => tr.id === id) ??
        (projectRef.current?.tracks.tracks ?? []).find((tr) => tr.id === id) ??
        null,
    }));
  const watermarkObject = () =>
    new WatermarkObject(
      () => ({ t: tRef.current, value: configRef.current?.export.watermark ?? null }),
      { onChange: patchWatermarkIntent },
    );
  const importObject = (id: string) =>
    new ImportObject(id, () => ({
      t: tRef.current,
      record: projectApiRef.current.project?.file.imports.find((i) => i.id === id) ?? null,
      project: projectApiRef.current.project,
    }));
  const markerObject = (id: string) =>
    new MarkerObject(id, () => ({
      t: tRef.current,
      marker:
        Object.values(projectApiRef.current?.infoMarkers ?? {})
          .flat()
          .find((m) => m.id === id) ??
        projectRef.current?.timeline?.markers.find((m) => m.id === id) ??
        null,
      flags: configRef.current?.flags ?? [],
    }));
  const queueClipObject = (id: string) =>
    new QueueClipObject(
      id,
      () => ({ t: tRef.current, clips: projectRef.current?.clips?.clips ?? [] }),
      { onChange: (clips) => void persistClips(clips) },
    );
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
  const trimClip = useCallback(
    (which: "in" | "out") => {
      const clips = projectRef.current?.clips?.clips ?? [];
      const clip = clips.find((c) => currentTime > c.in && currentTime < c.out);
      if (!clip) {
        setNotice(t("notice.clip_at_playhead_required"));
        return;
      }
      persistClips(
        clips.map((c) => {
          if (c.id !== clip.id) return c;
          return which === "in"
            ? { ...c, in: Math.min(currentTime, c.out - 1) }
            : { ...c, out: Math.max(currentTime, c.in + 1) };
        }),
      );
    },
    [currentTime, persistClips, t],
  );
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
    const deps = await api.depsStatus().catch((err) => {
      reportError(err);
      return null;
    });
    if (deps && !deps.ffmpeg) {
      setSettingsTab("deps");
      setSettingsOpen(true);
      setNotice(t("help.ffmpeg_missing"));
      return;
    }
    setRendering(true);
    setRenderReport(null);
    setRenderProgress(null);
    await api
      .renderClips(p.video_path, queue, watermarkJob())
      .then((report) => {
        setRenderReport(report);
        if (report.errors.length > 0) {
          setNotice(t("notice.render_errors", report.errors.map(([n]) => n).join(", ")));
        }
      })
      .catch((e) => {
        setNotice(String(e));
        reportError(e);
      })
      .finally(() => {
        setRendering(false);
        setRenderProgress(null);
      });
  }, [t]);
  const startRenderFull = useCallback(async () => {
    const p = projectRef.current;
    if (!p?.video_path) return;
    const deps = await api.depsStatus().catch((err) => {
      reportError(err);
      return null;
    });
    if (deps && !deps.ffmpeg) {
      setSettingsTab("deps");
      setSettingsOpen(true);
      setNotice(t("help.ffmpeg_missing"));
      return;
    }
    setRendering(true);
    setRenderReport(null);
    setRenderProgress(null);
    await api
      .renderFullVideo(p.video_path, watermarkJob())
      .then((report) => {
        setRenderReport(report);
        if (report.errors.length > 0) {
          setNotice(t("notice.render_errors", report.errors.map(([n]) => n).join(", ")));
        }
      })
      .catch((e) => {
        setNotice(String(e));
        reportError(e);
      })
      .finally(() => {
        setRendering(false);
        setRenderProgress(null);
      });
  }, [t]);
  const exportProjectVideo = useCallback(async () => {
    const dir = projectApi.project?.dir;
    if (!dir) {
      setNotice(t("notice.project_required"));
      return;
    }
    const deps = await api.depsStatus().catch((err) => {
      reportError(err);
      return null;
    });
    if (deps && !deps.ffmpeg) {
      setSettingsTab("deps");
      setSettingsOpen(true);
      setNotice(t("help.ffmpeg_missing"));
      return;
    }
    const ext = config?.export.container === "mkv" ? "mkv" : "mp4";
    const out = await api
      .pickSaveFile(`${projectApi.project?.file.name || "project"}.${ext}`, ext)
      .catch((err) => {
        reportError(err);
        return null;
      });
    if (!out) return;
    setRendering(true);
    setRenderReport(null);
    setRenderProgress(null);
    await api
      .projectRender(dir, out)
      .then((report) => {
        setRenderReport(report);
        if (report.errors.length > 0) {
          setNotice(t("notice.render_errors", report.errors.map(([n]) => n).join(", ")));
        }
      })
      .catch((e) => {
        setNotice(String(e));
        reportError(e);
      })
      .finally(() => {
        setRendering(false);
        setRenderProgress(null);
      });
  }, [config?.export.container, projectApi.project, t]);
  const exportProjectArchive = useCallback(async () => {
    const p = projectRef.current;
    if (!p?.video_path) return;
    await api
      .exportProject(p.project_dir, p.video_path)
      .then((path) => {
        if (path) setNotice(t("notice.project_exported", path));
      })
      .catch((e) => {
        setNotice(String(e));
        reportError(e);
      });
  }, [t]);
  const saveProject = useCallback(async () => {
    const p = projectRef.current;
    if (!p?.video_path) return;
    await api
      .projectSave(p.project_dir, p.video_path)
      .then((path) => {
        setNotice(t("notice.project_saved", path));
      })
      .catch((e) => {
        setNotice(String(e));
        reportError(e);
      });
  }, [t]);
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
      .catch((err) => {
      reportError(err);
      setTrackProgress(null);
    });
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
    if (!video) return;
    const map = v2ModeRef.current ? masterMapRef.current : null;
    video.currentTime = t - (map?.start ?? 0) + (map?.in ?? 0);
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
  razorRef.current = () => {
    const clip = splitClipAtPlayhead;
    if (!clip) {
      setNotice(t("notice.clip_at_playhead_required"));
      return;
    }
    void projectApi
      .splitClip(clip.id, currentTime, t("timeline.split_suffix"))
      .catch(reportError);
  };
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
        case "KeyS":
          razorRef.current();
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
        <Button onClick={() => {
            setSettingsTab(undefined);
            setSettingsOpen(true);
          }}>
          {t("app.settings")}
        </Button>
        <span className="spacer" />
        <Button
          className={status?.recording ? "rec" : undefined}
          title={t("app.rec_tip")}
          disabled={!status?.obs_connected}
          onClick={() => void obsAction(status?.recording ? "stop_record" : "start_record")}
        >
          {status?.recording ? t("app.stop_rec") : t("app.start_rec")}
        </Button>
        <Button
          className={status?.streaming ? "rec" : undefined}
          title={t("app.stream_tip")}
          disabled={!status?.obs_connected}
          onClick={() => {
            if (status?.streaming) void obsAction("stop_stream");
            else setStreamDialog(true);
          }}
        >
          {status?.streaming ? t("app.stop_stream") : t("app.start_stream")}
        </Button>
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
      <ErrorPopup t={t} />
      {notice && (
        <div className="notice" onClick={() => setNotice(null)}>
          {notice}
        </div>
      )}
      {updateInfo && (
        <Button className="notice" onClick={() => {
            setSettingsTab("help");
            setSettingsOpen(true);
          }}>
          {t("notice.update_available", updateInfo.version)}
        </Button>
      )}
      <div className="main">
        <div className="left">
          <div className="video-wrap" data-playing={videoPlaying || undefined}>
          <video
            ref={videoRef}
            className={v2Mode ? "video-main video-main-hidden" : "video-main"}
            src={(v2Mode ? masterSrc : videoSrc) ?? undefined}
            preload="auto"
            onLoadedMetadata={(e) => {
              if (!v2ModeRef.current) setDuration(e.currentTarget.duration || 600);
              logMedia("loadedmetadata");
            }}
            onPlay={() => {
              setVideoPlaying(true);
              for (const v of Object.values(layerEls.current))
                if (v) void v.play().catch(reportError);
            }}
            onPause={() => {
              setVideoPlaying(false);
              for (const v of Object.values(layerEls.current)) if (v) v.pause();
            }}
            onCanPlay={() => logMedia("canplay")}
            onPlaying={() => logMedia("playing-event")}
            onStalled={() => logMedia("stalled")}
            onWaiting={() => logMedia("waiting")}
            onTimeUpdate={(e) => {
              const map = v2ModeRef.current ? masterMapRef.current : null;
              const at = e.currentTarget.currentTime;
              setCurrentTime(map ? map.start + at - map.in : at);
            }}
            onError={() => {
              logMedia("error");
              setNotice(t("notice.video_open_failed"));
            }}
            onClick={togglePlay}
          />
          <Button className="video-play-overlay" title={videoPlaying ? t("app.pause") : t("app.play")} onClick={togglePlay}>
            {videoPlaying ? (
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M6 5h4v14H6zM14 5h4v14h-4z" />
              </svg>
            ) : (
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M8 5v14l11-7z" />
              </svg>
            )}
          </Button>
          <div className="preview-overlay">
            {config?.export.watermark.enabled && config.export.watermark.image ? (
              <PreviewWatermark
                wm={config.export.watermark}
                onSelect={() => setSelection(selectObject(watermarkObject()))}
                onChange={patchWatermarkIntent}
              />
            ) : null}
            {previewLayers.map((tr) => (
              <div key={tr.id} className="preview-layer-clip">
                <video
                  className="preview-layer"
                  muted
                  loop
                  src={
                    project ? convertFileSrc(`${project.project_dir}/${tr.file}`) : undefined
                  }
                  ref={(el) => {
                    layerEls.current[tr.id] = el;
                    layerVars(el, tr);
                  }}
                  onLoadedMetadata={(e) => {
                    const el = e.currentTarget;
                    el.currentTime = Math.max(0.001, videoRef.current?.currentTime ?? 0);
                    layerVars(el, tr);
                  }}
                />
              </div>
            ))}
            {v2Clips.map(({ clip, src }) => (
              <div key={clip.id} className="preview-layer-clip">
                {clip.kind === "video" ? (
                  <video
                    className="preview-layer"
                    muted
                    loop
                    src={src}
                    ref={(el) => {
                      v2Els.current[clip.id] = el;
                      v2ClipVars(el, clip);
                    }}
                    onLoadedMetadata={(e) => {
                      const target = (clip.in ?? 0) + (currentTime - clip.start);
                      e.currentTarget.currentTime = Math.max(0.001, target);
                      v2ClipVars(e.currentTarget, clip);
                    }}
                  />
                ) : (
                  <img
                    className="preview-layer"
                    alt=""
                    src={src}
                    ref={(el) => {
                      v2Els.current[clip.id] = el;
                      v2ClipVars(el, clip);
                    }}
                    onLoad={(e) => v2ClipVars(e.currentTarget, clip)}
                  />
                )}
              </div>
            ))}
            {cropClip && cropMediaPath && (
              <CropOverlay
                t={t}
                clip={cropClip}
                mediaPath={cropMediaPath}
                onPatch={(crop) =>
                  void projectApi.patchClip(cropClip.id, { crop }).catch(reportError)
                }
                onClose={() => setCropClipId(null)}
              />
            )}
            {previewTextClips.map((clip) => (
              <div
                key={clip.id}
                className="preview-item-wrap"
                ref={(el) => clipTextVars(el, clip)}
              >
                <div className="preview-item preview-text">{clip.text}</div>
              </div>
            ))}
            {previewItems.map(({ item, trackId }) => (
              <div
                key={item.id}
                className="preview-item-wrap"
                ref={(el) => itemVars(el, item)}
                onPointerDown={(e) => {
                  setSelectedItem({ trackId, itemId: item.id });
                  const wrap = e.currentTarget as HTMLElement;
                  startBoxDrag(
                    e,
                    { x: item.x, y: item.y, w: item.w },
                    "move",
                    (b) => itemVars(wrap, { ...item, x: b.x, y: b.y, w: b.w }),
                    (b) => changeOverlayItem(trackId, { ...item, x: b.x, y: b.y, w: b.w }),
                  );
                }}
              >
                {item.kind === "text" ? (
                  <div className="preview-item preview-text">{item.text}</div>
                ) : (
                  <img
                    className="preview-item"
                    alt=""
                    src={
                      project ? convertFileSrc(`${project.project_dir}/${item.source}`) : undefined
                    }
                  />
                )}
                <span
                  className="preview-item-resize"
                  onPointerDown={(e) => {
                    const wrap = e.currentTarget.parentElement;
                    startBoxDrag(
                      e,
                      { x: item.x, y: item.y, w: item.w },
                      "resize",
                      (b) => {
                        if (wrap) itemVars(wrap, { ...item, w: b.w });
                      },
                      (b) => changeOverlayItem(trackId, { ...item, w: b.w }),
                    );
                  }}
                />
              </div>
            ))}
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
            <Button onClick={togglePlay}>⏯</Button>
            <span className="time">{fmtHms(currentTime)}</span>
            <span className="time dim">/ {fmtHms(duration)}</span>
            <span className="spacer" />
            <label>
              {t("app.flag_label")}{" "}
              <Select value={currentFlag} onChange={(e) => setCurrentFlag(e.target.value)}>
                {(config?.flags ?? []).map((f) => (
                  <option key={f.id} value={f.id}>
                    {f.emoji} {f.name}
                  </option>
                ))}
              </Select>
            </label>
            <Button onClick={() => addMarker(currentTime, currentFlag)} disabled={!project}>
              {t("app.flag_button")}
            </Button>
            <span className="spacer" />
            <IconButton large title={t("app.btn_in_tip")} onClick={toggleInPoint} disabled={!project}>
              <IconIn />
            </IconButton>
            <IconButton large title={t("app.btn_out_tip")} onClick={toggleOutPoint} disabled={!project}>
              <IconOut />
            </IconButton>
            <IconButton large title={t("app.btn_scissors_tip")} onClick={addClip} disabled={!project}>
              <IconScissors />
            </IconButton>
            <IconButton large title={t("app.trim_in_tip")} onClick={() => trimClip("in")} disabled={!clipAtPlayhead}>
              <IconTrimStart />
            </IconButton>
            <IconButton large title={t("app.trim_out_tip")} onClick={() => trimClip("out")} disabled={!clipAtPlayhead}>
              <IconTrimEnd />
            </IconButton>
            <IconButton
              large
              title={t("app.razor_tip")}
              disabled={!splitClipAtPlayhead}
              onClick={() => razorRef.current()}
            >
              <IconScissors />
            </IconButton>
            <span className="time dim">
              {t("app.in_out", inPoint !== null ? fmtHms(inPoint) : "—", outPoint !== null ? fmtHms(outPoint) : "—")}
            </span>
          </div>
          <div className="timeline-toggles">
            <span className="dim">{t("app.show")}</span>
            <label>
              <TextInput checked={showFlags} onChange={(e) => setShowFlags(e.target.checked)}  type="checkbox"/>
              <span className="track-key" data-track="flags">{t("app.flags")}</span>
            </label>
            <label>
              <TextInput checked={showApm} onChange={(e) => setShowApm(e.target.checked)}  type="checkbox"/>
              <span className="track-key" data-track="apm">{t("app.apm")}</span>
            </label>
            <label>
              <TextInput checked={showMic} onChange={(e) => setShowMic(e.target.checked)}  type="checkbox"/>
              <span className="track-key" data-track="mic">{t("app.mic")}</span>
            </label>
            <label>
              <TextInput checked={showDynamic} onChange={(e) => setShowDynamic(e.target.checked)}  type="checkbox"/>
              <span className="track-key" data-track="dyn">{t("app.dynamic")}</span>
            </label>
            <label>
              <TextInput checked={showHighlights} onChange={(e) => setShowHighlights(e.target.checked)}  type="checkbox"/>
              <span className="track-key" data-track="highlights">{t("app.highlights")}</span>
            </label>
            <label>
              <TextInput checked={showTranscript} onChange={(e) => setShowTranscript(e.target.checked)}  type="checkbox"/>
              <span className="track-key" data-track="transcript">{t("app.transcript")}</span>
            </label>
            <label>
              <TextInput checked={showClips} onChange={(e) => setShowClips(e.target.checked)}  type="checkbox"/>
              <span className="track-key" data-track="clips">{t("app.clips")}</span>
            </label>
            <IconButton
              className={markersLocked ? "locked" : undefined}
              title={markersLocked ? t("app.lock_on") : t("app.lock_off")}
              onClick={() => setMarkersLocked(!markersLocked)}
            >
              {markersLocked ? "🔒" : "🔓"}
            </IconButton>
            <Select title={t("timeline.style")} aria-label={t("timeline.style")} value={config.timeline.style} onChange={(e) => {
                const style = e.target.value as "bars" | "curve" | "filled";
                const next: Config = {
                  ...config,
                  timeline: { ...config.timeline, style },
                };
                setConfig(next);
                void api.saveConfig(next).catch(reportError);
              }}>
              <option value="bars">{t("timeline.style_bars")}</option>
              <option value="curve">{t("timeline.style_curve")}</option>
              <option value="filled">{t("timeline.style_filled")}</option>
            </Select>
          </div>
          <Timeline
            t={t}
            height={timelineHeight}
            duration={Math.max(duration, projectApi.timeline ? timelineExtent(projectApi.timeline) : 0)}
            v2={projectApi.timeline}
            infoMarkers={projectApi.infoMarkers}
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
            onV2ClipMove={(clipId, start) =>
              void projectApi.moveClip(clipId, start).catch(reportError)
            }
            onV2ClipSetWindow={(clipId, start, inT, outT) =>
              void projectApi.setClipWindow(clipId, start, inT, outT).catch(reportError)
            }
            onV2ClipSplit={(clipId, at) =>
              void projectApi.splitClip(clipId, at, t("timeline.split_suffix")).catch(reportError)
            }
            onV2ClipExtractAudio={(clipId) => void projectApi.extractAudio(clipId).catch(reportError)}
            onV2ClipCrop={(clipId) => setCropClipId(clipId)}
            onV2ClipDelete={(clipId) => void projectApi.deleteClip(clipId).catch(reportError)}
            onV2ClipDuplicate={(clipId) => {
              const clip = findClip(projectApi.timeline, clipId);
              if (clip?.import)
                void projectApi
                  .createClip(clip.import, clip.start + (clip.end - clip.start))
                  .catch(reportError);
            }}
            onImportDrop={(importId, at) =>
              void projectApi.createClip(importId, at).catch(reportError)
            }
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
                .catch(reportError);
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
            onAssetDrop={(trackId, kind, path, at) => {
              const p = projectRef.current;
              if (!p) return;
              void api
                .libraryImport(path, p.project_dir)
                .then((item) => placeAsset(trackId, kind, item.name, at))
                .catch(reportError);
              seek(at);
            }}
            onFilesDrop={(paths, trackId, at) => {
              const p = projectRef.current;
              if (!p) return;
              let chain: Promise<unknown> = Promise.resolve();
              for (const src of paths) {
                chain = chain
                  .then(() => api.libraryImport(src, p.project_dir))
                  .then((item) => {
                    placeAsset(trackId, item.kind, item.name, at);
                  });
              }
              chain.catch(reportError);
              seek(at);
            }}
            onTrackReorder={(from, to) => {
              const p = projectRef.current;
              if (!p) return;
              const list = [...p.tracks.tracks];
              if (from < 0 || to < 0 || from >= list.length || to >= list.length) return;
              const [moved] = list.splice(from, 1);
              list.splice(to, 0, moved);
              const next = { ...p.tracks, tracks: list };
              void api
                .saveTracks(p.project_dir, next)
                .then(() => setProject((cur) => (cur ? { ...cur, tracks: next } : cur)))
                .catch(reportError);
            }}
            onAddTrack={(kind) => {
              const p = projectRef.current;
              if (!p) return;
              const label = kind === "audio" ? t("tracks.audio_track") : t("tracks.video_track");
              const name = `${label} ${p.tracks.tracks.filter((x) => x.kind === kind).length + 1}`;
              void api
                .addTrack(p.project_dir, kind, "", name)
                .then((tracks) => setProject((cur) => (cur ? { ...cur, tracks } : cur)))
                .catch(reportError);
            }}
            onDeleteTrack={(id) => {
              const p = projectRef.current;
              if (!p) return;
              void api
                .deleteTrack(p.project_dir, id)
                .then((tracks) => setProject((cur) => (cur ? { ...cur, tracks } : cur)))
                .catch(reportError);
            }}
            onAddTextItem={(trackId, at) =>
              addOverlayItem(trackId, "text", "", t("overlay.default_text"), at)
            }
            onSelectMarker={(id) => {
              setSelectedMarkerId(id);
              setSelection(selectObject(id ? markerObject(id) : timelineObject()));
            }}
            selectedClipId={selection.clipIds[0] ?? null}
            selectedTrackId={selection.trackIds[0] ?? null}
            onSelectClip={(id) =>
              setSelection(
                id ? { ...selectClips([id]), object: clipObject(id) } : selectObject(timelineObject()),
              )
            }
            onSelectTrack={(id) =>
              setSelection(
                id ? { ...selectTracks([id]), object: trackObject(id) } : selectObject(timelineObject()),
              )
            }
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
            selection={selection}
            inspector={<Inspector t={t} object={selection.object ?? timelineObject()} />}
            project={
              <ProjectPanel
                t={t}
                project={projectApi}
                currentTime={currentTime}
                onRowSelect={(record) => setSelection(selectObject(importObject(record.id)))}
              />
            }
            analysis={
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
                    void api.saveConfig(next).catch(reportError);
                  }}
                  onProcess={() => void runDynamic(project.video_path!)}
                  onCancel={() => void api.dynamicCancel()}
                />
              ) : (
                <EmptyState>{t("sidebar.open_video")}</EmptyState>
              )
            }
            transcript={
              <TranscriptPanel
                t={t}
                project={projectApi.project}
                timeline={projectApi.timeline}
                selection={selection}
                currentTime={currentTime}
                defaultLanguage={config.stt.language}
                sttEngine={config.stt.engine}
                defaultModel={config.stt.model}
                onModelChange={(model) => {
                  const next: Config = { ...config, stt: { ...config.stt, model } };
                  setConfig(next);
                  void api.saveConfig(next).catch(reportError);
                }}
                onPickPhrase={pickPhrase}
                onSegmentsChange={setTranscriptSegments}
                onTranscribe={(mediaId, language, resume) =>
                  projectApi.transcribeMedia(mediaId, language, resume).then(() => undefined)
                }
                onPatchPhrase={projectApi.patchPhrase}
                onDeletePhrase={projectApi.deletePhrase}
                onGenerateSubs={projectApi.subsGenerate}
              />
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
                <EmptyState>{t("sidebar.open_video")}</EmptyState>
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
                onSelect={(clip) => setSelection(selectObject(queueClipObject(clip.id)))}
                onRender={startRender}
                onRenderFull={() => void startRenderFull()}
                onExportProject={() => void exportProjectArchive()}
                onExportProjectVideo={() => void exportProjectVideo()}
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
