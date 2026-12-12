import { useEffect, useRef } from "react";
import { api } from "./api";
import { reportError } from "./errors";
import { useTauriEvent } from "./useTauriEvent";
import type { TFn } from "./i18n";
import type {
  ApmSample,
  Clip,
  DynSample,
  FlagDef,
  Marker,
  MicSample,
  Track,
  TrackKind,
  TrackSample,
  TranscriptSegment,
} from "./types";
import { clampView, rootUnit, timelineLayout, xToTime, type TimelineLayout } from "./timeline/geometry";
import {
  buildHeat,
  buildLaneHeat,
  type HeatCache,
  type HeatColors,
  type HeatStyle,
  type LaneHeatCache,
  type LaneHeatItem,
} from "./timeline/heat";
import { drawTimeline } from "./timeline/draw";
import { drawOverview } from "./timeline/overview";
import { useFileDrop } from "./useFileDrop";
import {
  hitClip,
  hitEdge,
  hitHighlight,
  hitItem,
  hitMarker,
  laneIndexAt,
  type Drag,
  type HitState,
} from "./timeline/interaction";
import TrackHeaders from "./timeline/ui/TrackHeaders";
import OverviewStrip from "./timeline/ui/OverviewStrip";
import ScrollBar from "./timeline/ui/ScrollBar";
import ZoomControl from "./timeline/ui/ZoomControl";

interface Props {
  t: TFn;
  height: number;
  duration: number;
  currentTime: number;
  viewStart: number;
  pxPerSec: number;
  markers: Marker[];
  clips: Clip[];
  apm: ApmSample[];
  mic: MicSample[];
  dynamic: DynSample[];
  highlights: { start: number; end: number }[];
  transcript: TranscriptSegment[];
  tracks: Track[];
  trackSamples: Record<string, TrackSample[]>;
  showFlags: boolean;
  showApm: boolean;
  showMic: boolean;
  showDynamic: boolean;
  showHighlights: boolean;
  showTranscript: boolean;
  showClips: boolean;
  markersLocked: boolean;
  inPoint: number | null;
  outPoint: number | null;
  flags: Map<string, FlagDef>;
  selectedMarkerId: string | null;
  onViewChange: (viewStart: number, pxPerSec: number) => void;
  onSeek: (t: number) => void;
  onMarkerMove: (id: string, t: number) => void;
  onClipMove: (id: string, inT: number, outT: number) => void;
  onEdgeMove: (which: "in" | "out", t: number) => void;
  onHighlightMove: (index: number, start: number, end: number) => void;
  focusRange: { start: number; end: number; nonce: number } | null;
  heatStyle: HeatStyle;
  heatOpacity: number;
  colors: HeatColors;
  onSelectMarker: (id: string | null) => void;
  selectedItemId: string | null;
  onSelectItem: (trackId: string, itemId: string | null) => void;
  onAssetDrop: (trackId: string, kind: "image" | "audio", name: string, t: number) => void;
  onFilesDrop: (paths: string[], trackId: string, at: number) => void;
  onTrackReorder: (fromIndex: number, toIndex: number) => void;
  onAddTrack: (kind: TrackKind) => void;
  onDeleteTrack: (id: string) => void;
  onAddTextItem: (trackId: string, t: number) => void;
}

export default function Timeline(props: Props) {
  const wrapRef = useRef<HTMLDivElement>(null);
  const ovRef = useRef<HTMLCanvasElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const dragRef = useRef<Drag>(null);
  const thumbRef = useRef<HTMLDivElement>(null);
  const trackRef = useRef<HTMLDivElement>(null);
  const barDragRef = useRef<{ startX: number; startView: number; barW: number } | null>(null);
  const heatRef = useRef<HeatCache | null>(null);
  const lanesRef = useRef<LaneHeatCache | null>(null);
  const propsRef = useRef(props);
  propsRef.current = props;
  const drawRef = useRef<() => void>(() => {});

  const clamp = (vs: number, pps: number, width: number) =>
    clampView(vs, pps, width, propsRef.current.duration);
  const layoutOf = (): TimelineLayout => {
    const wrap = wrapRef.current!;
    return timelineLayout(wrap.clientHeight, rootUnit(), propsRef.current.tracks.length);
  };
  const hitState = (): HitState => {
    const p = propsRef.current;
    return {
      viewStart: p.viewStart,
      pxPerSec: p.pxPerSec,
      duration: p.duration,
      markers: p.markers,
      clips: p.clips,
      highlights: p.highlights,
      tracks: p.tracks,
      showFlags: p.showFlags,
      showClips: p.showClips,
      showHighlights: p.showHighlights,
      inPoint: p.inPoint,
      outPoint: p.outPoint,
    };
  };

  const draw = () => {
    const canvas = canvasRef.current;
    const wrap = wrapRef.current;
    if (!canvas || !wrap) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const p = propsRef.current;
    const dpr = window.devicePixelRatio || 1;
    const w = wrap.clientWidth;
    const h = wrap.clientHeight;
    const u = rootUnit();
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const APM_COL_PX = 4 * u;
    const cached = heatRef.current;
    const heat =
      cached &&
      cached.pxPerSec === p.pxPerSec &&
      cached.duration === p.duration &&
      cached.colPx === APM_COL_PX &&
      cached.apmSrc === p.apm &&
      cached.micSrc === p.mic &&
      cached.dynSrc === p.dynamic
        ? cached
        : buildHeat(p.pxPerSec, p.duration, APM_COL_PX, p.apm, p.mic, p.dynamic);
    heatRef.current = heat;
    const laneTracks = p.tracks.slice(1);
    const laneCache = lanesRef.current;
    const laneHeat: LaneHeatItem[] =
      laneCache &&
      laneCache.pxPerSec === p.pxPerSec &&
      laneCache.duration === p.duration &&
      laneCache.colPx === APM_COL_PX &&
      laneCache.src === p.trackSamples &&
      laneCache.tracks === p.tracks
        ? laneCache.items
        : laneTracks.map((track) => ({
            id: track.id,
            ...buildLaneHeat(p.pxPerSec, p.duration, APM_COL_PX, p.trackSamples[track.id] ?? []),
          }));
    lanesRef.current = {
      pxPerSec: p.pxPerSec,
      duration: p.duration,
      colPx: APM_COL_PX,
      src: p.trackSamples,
      tracks: p.tracks,
      items: laneHeat,
    };
    drawTimeline(ctx, {
      w,
      h,
      u,
      viewStart: p.viewStart,
      pxPerSec: p.pxPerSec,
      currentTime: p.currentTime,
      duration: p.duration,
      markers: p.markers,
      clips: p.clips,
      flags: p.flags,
      selectedMarkerId: p.selectedMarkerId,
      selectedItemId: p.selectedItemId,
      inPoint: p.inPoint,
      outPoint: p.outPoint,
      highlights: p.highlights,
      transcript: p.transcript,
      tracks: p.tracks,
      showFlags: p.showFlags,
      showApm: p.showApm,
      showMic: p.showMic,
      showDynamic: p.showDynamic,
      showHighlights: p.showHighlights,
      showTranscript: p.showTranscript,
      showClips: p.showClips,
      heatStyle: p.heatStyle,
      heatOpacity: p.heatOpacity,
      colors: p.colors,
      heat,
      laneHeat,
      drag: dragRef.current,
    });
    const lay = timelineLayout(h, u, p.tracks.length);
    const root = document.documentElement;
    root.style.setProperty("--tl-ruler-h", `${lay.rulerH}px`);
    root.style.setProperty("--tl-lane-h", `${lay.laneH}px`);
    const thumb = thumbRef.current;
    const bar = trackRef.current;
    if (thumb && bar && p.duration > 0) {
      const trackW = bar.clientWidth;
      const viewLen = w / p.pxPerSec;
      const thumbW = Math.min(trackW, Math.max(24, (viewLen / p.duration) * trackW));
      const left = Math.min(trackW - thumbW, (p.viewStart / p.duration) * trackW);
      root.style.setProperty("--thumb-w", `${(thumbW / trackW) * 100}%`);
      root.style.setProperty("--thumb-left", `${(Math.max(0, left) / trackW) * 100}%`);
    }
    const ov = ovRef.current;
    if (ov) {
      const octx = ov.getContext("2d");
      const ow = ov.clientWidth;
      const oh = ov.clientHeight;
      if (octx && ow > 0 && oh > 0) {
        if (ov.width !== Math.round(ow * dpr) || ov.height !== Math.round(oh * dpr)) {
          ov.width = Math.round(ow * dpr);
          ov.height = Math.round(oh * dpr);
        }
        octx.setTransform(dpr, 0, 0, dpr, 0, 0);
        drawOverview(octx, {
          w: ow,
          h: oh,
          u,
          duration: p.duration,
          viewStart: p.viewStart,
          viewLen: w / p.pxPerSec,
          highlights: p.highlights,
          clips: p.clips.map((c) => ({ in: c.in, out: c.out })),
          markers: p.markers,
          inPoint: p.inPoint,
          outPoint: p.outPoint,
        });
      }
    }
  };
  drawRef.current = draw;

  useTauriEvent("mcp://timeline-snapshot", () => {
    const canvas = canvasRef.current;
    void api
      .mcpTimelineSnapshot(canvas ? canvas.toDataURL("image/png") : "")
      .catch(reportError);
  });

  useEffect(() => {
    document.documentElement.style.setProperty("--timeline-h", `${props.height}px`);
  }, [props.height]);
  useEffect(() => {
    draw();
  });
  useEffect(() => {
    const fr = props.focusRange;
    const canvas = canvasRef.current;
    if (!fr || !canvas) return;
    const width = canvas.clientWidth;
    if (width <= 0) return;
    const pps = Math.max(props.pxPerSec, width / Math.max(1, fr.end - fr.start) / 2);
    const vs = clamp((fr.start + fr.end) / 2 - width / pps / 2, pps, width);
    props.onViewChange(vs, pps);
  }, [props.focusRange?.nonce]);
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const { currentTime, viewStart, pxPerSec } = props;
    const width = canvas.clientWidth;
    if (width <= 0 || props.duration <= 0) return;
    const viewEnd = viewStart + width / pxPerSec;
    if (currentTime >= viewStart && currentTime <= viewEnd) return;
    props.onViewChange(clamp(currentTime - width / pxPerSec / 4, pxPerSec, width), pxPerSec);
  }, [props.currentTime]);
  useEffect(() => {
    const canvas = canvasRef.current;
    const width = canvas?.clientWidth ?? 0;
    const duration = props.duration;
    if (width <= 0 || duration <= 0) return;
    props.onViewChange(0, width / duration);
  }, [props.duration]);
  useEffect(() => {
    const wrap = wrapRef.current;
    if (!wrap) return;
    const observer = new ResizeObserver(() => drawRef.current());
    observer.observe(wrap);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const p = propsRef.current;
      const rect = canvas.getBoundingClientRect();
      const x = e.clientX - rect.left;
      const width = rect.width;
      if (e.ctrlKey || e.metaKey) {
        const cursorT = xToTime(x, p.viewStart, p.pxPerSec);
        const factor = e.deltaY < 0 ? 1.25 : 0.8;
        const minPps = width / Math.max(1, p.duration);
        const pps = Math.min(Math.max(minPps, p.pxPerSec * factor), 500);
        p.onViewChange(clamp(cursorT - x / pps, pps, width), pps);
        return;
      }
      const delta = (e.deltaX !== 0 ? e.deltaX : e.deltaY) * (e.deltaMode === 1 ? 40 : 1);
      p.onViewChange(clamp(p.viewStart + delta / p.pxPerSec, p.pxPerSec, width), p.pxPerSec);
    };
    canvas.addEventListener("wheel", onWheel, { passive: false });
    return () => canvas.removeEventListener("wheel", onWheel);
  }, []);

  const mouseX = (e: React.MouseEvent): number => {
    const rect = canvasRef.current!.getBoundingClientRect();
    return e.clientX - rect.left;
  };
  const mouseY = (e: React.MouseEvent): number => {
    const rect = canvasRef.current!.getBoundingClientRect();
    return e.clientY - rect.top;
  };
  const onMouseDown = (e: React.MouseEvent) => {
    const p = propsRef.current;
    const x = mouseX(e);
    const y = mouseY(e);
    const t = Math.min(Math.max(0, xToTime(x, p.viewStart, p.pxPerSec)), p.duration);
    const hs = hitState();
    const lay = layoutOf();
    const edge = hitEdge(x, hs);
    if (edge && !e.shiftKey && e.button === 0 && !p.markersLocked) {
      dragRef.current = { mode: "edge", which: edge, t };
      draw();
      return;
    }
    const hlIndex = hitHighlight(x, y, hs, lay);
    if (hlIndex !== null && !e.shiftKey && e.button === 0 && !p.markersLocked) {
      const hl = p.highlights[hlIndex];
      dragRef.current = {
        mode: "hl",
        index: hlIndex,
        grabT: t,
        start: hl.start,
        end: hl.end,
        delta: 0,
      };
      draw();
      return;
    }
    const clip = hitClip(x, y, hs, lay);
    if (clip && !e.shiftKey && e.button === 0 && !p.markersLocked) {
      dragRef.current = { mode: "clip", id: clip.id, grabT: t, in: clip.in, out: clip.out, delta: 0 };
      draw();
      return;
    }
    const marker = hitMarker(x, hs);
    if (marker && !e.shiftKey && e.button === 0 && !p.markersLocked) {
      dragRef.current = { mode: "marker", id: marker.id, t: marker.t };
      p.onSelectMarker(marker.id);
      draw();
      return;
    }
    const itemHit = hitItem(x, y, hs, lay);
    if (itemHit && !e.shiftKey && e.button === 0) {
      p.onSelectItem(itemHit.trackId, itemHit.item.id);
      draw();
      return;
    }
    if (marker && p.markersLocked) {
      p.onSelectMarker(marker.id);
    }
    if (e.shiftKey || e.button === 1) {
      dragRef.current = { mode: "pan", startX: e.clientX, startView: p.viewStart };
      return;
    }
    dragRef.current = { mode: "scrub" };
    p.onSeek(t);
  };
  const updateCursor = (x: number, y: number) => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const p = propsRef.current;
    const hs = hitState();
    const movable =
      hitClip(x, y, hs, layoutOf()) ||
      hitMarker(x, hs) ||
      hitHighlight(x, y, hs, layoutOf()) !== null ||
      hitEdge(x, hs);
    if (movable && !p.markersLocked) canvas.dataset.cursor = "grab";
    else if (movable) canvas.dataset.cursor = "pointer";
    else canvas.dataset.cursor = "crosshair";
  };
  const onMouseMove = (e: React.MouseEvent) => {
    const drag = dragRef.current;
    const canvas = canvasRef.current;
    if (!drag) {
      updateCursor(mouseX(e), mouseY(e));
      return;
    }
    if (canvas)
      canvas.dataset.cursor =
        drag.mode === "clip" || drag.mode === "marker" || drag.mode === "hl" || drag.mode === "edge"
          ? "grabbing"
          : "crosshair";
    const p = propsRef.current;
    const x = mouseX(e);
    if (drag.mode === "marker") {
      drag.t = Math.min(Math.max(0, xToTime(x, p.viewStart, p.pxPerSec)), p.duration);
      draw();
    } else if (drag.mode === "clip") {
      const t = xToTime(x, p.viewStart, p.pxPerSec);
      let delta = t - drag.grabT;
      delta = Math.max(delta, -drag.in);
      delta = Math.min(delta, Math.max(0, p.duration - drag.out));
      drag.delta = delta;
      draw();
    } else if (drag.mode === "edge") {
      drag.t = Math.min(Math.max(0, xToTime(x, p.viewStart, p.pxPerSec)), p.duration);
      draw();
    } else if (drag.mode === "hl") {
      const t = xToTime(x, p.viewStart, p.pxPerSec);
      let delta = t - drag.grabT;
      delta = Math.max(delta, -drag.start);
      delta = Math.min(delta, Math.max(0, p.duration - drag.end));
      drag.delta = delta;
      draw();
    } else if (drag.mode === "pan") {
      const delta = e.clientX - drag.startX;
      p.onViewChange(
        clamp(drag.startView - delta / p.pxPerSec, p.pxPerSec, canvasRef.current!.clientWidth),
        p.pxPerSec,
      );
    } else {
      p.onSeek(Math.min(Math.max(0, xToTime(x, p.viewStart, p.pxPerSec)), p.duration));
    }
  };
  const onMouseUp = (e: React.MouseEvent) => {
    const drag = dragRef.current;
    dragRef.current = null;
    if (drag && drag.mode === "marker") propsRef.current.onMarkerMove(drag.id, drag.t);
    if (drag && drag.mode === "edge") propsRef.current.onEdgeMove(drag.which, drag.t);
    if (drag && drag.mode === "hl" && drag.delta !== 0) {
      propsRef.current.onHighlightMove(drag.index, drag.start + drag.delta, drag.end + drag.delta);
    }
    if (drag && drag.mode === "clip" && drag.delta !== 0) {
      propsRef.current.onClipMove(drag.id, drag.in + drag.delta, drag.out + drag.delta);
    }
    draw();
    updateCursor(mouseX(e), mouseY(e));
  };
  const onBarPointerDown = (e: React.PointerEvent) => {
    const p = propsRef.current;
    const track = trackRef.current;
    if (!track || p.duration <= 0) return;
    const rect = track.getBoundingClientRect();
    if (e.target !== thumbRef.current) {
      const viewLen = rect.width / p.pxPerSec;
      const frac = (e.clientX - rect.left) / rect.width;
      p.onViewChange(clamp(frac * p.duration - viewLen / 2, p.pxPerSec, rect.width), p.pxPerSec);
      return;
    }
    e.currentTarget.setPointerCapture(e.pointerId);
    barDragRef.current = { startX: e.clientX, startView: p.viewStart, barW: rect.width };
  };
  const onBarPointerMove = (e: React.PointerEvent) => {
    const d = barDragRef.current;
    const track = trackRef.current;
    if (!d || !track) return;
    const p = propsRef.current;
    const dx = e.clientX - d.startX;
    p.onViewChange(
      clamp(d.startView + (dx * p.duration) / d.barW, p.pxPerSec, track.clientWidth),
      p.pxPerSec,
    );
  };
  const onBarPointerUp = () => {
    barDragRef.current = null;
  };
  const onDoubleClick = (e: React.MouseEvent) => {
    const p = propsRef.current;
    const x = mouseX(e);
    const y = mouseY(e);
    const t = Math.min(Math.max(0, xToTime(x, p.viewStart, p.pxPerSec)), p.duration);
    const wrap = wrapRef.current;
    if (!wrap) return;
    const lane = laneIndexAt(y, wrap.clientHeight, rootUnit(), p.tracks.length);
    if (lane < 0 || lane >= p.tracks.length) return;
    if (p.tracks[lane].kind !== "video") return;
    p.onAddTextItem(p.tracks[lane].id, t);
  };
  const onDragOver = (e: React.DragEvent) => {
    if (e.dataTransfer.types.includes("application/x-leet-asset")) {
      e.preventDefault();
      e.dataTransfer.dropEffect = "copy";
    }
  };
  const trackForDrop = (y: number, kind: "image" | "audio") => {
    const p = propsRef.current;
    const wrap = wrapRef.current!;
    const want = kind === "audio" ? "audio" : "video";
    const lane = laneIndexAt(y, wrap.clientHeight, rootUnit(), p.tracks.length);
    if (lane >= 0 && lane < p.tracks.length) {
      return p.tracks[lane].kind === want ? p.tracks[lane] : null;
    }
    return p.tracks.find((tr) => tr.kind === want) ?? null;
  };
  const onDrop = (e: React.DragEvent) => {
    const raw = e.dataTransfer.getData("application/x-leet-asset");
    if (!raw) return;
    e.preventDefault();
    const payload: { name: string; kind: string } = JSON.parse(raw);
    if (payload.kind !== "image" && payload.kind !== "audio") return;
    const p = propsRef.current;
    const x = e.clientX - e.currentTarget.getBoundingClientRect().left;
    const y = e.clientY - e.currentTarget.getBoundingClientRect().top;
    const t = Math.min(Math.max(0, xToTime(x, p.viewStart, p.pxPerSec)), p.duration);
    const track = trackForDrop(y, payload.kind);
    if (!track) return;
    p.onAssetDrop(track.id, payload.kind, payload.name, t);
  };
  useFileDrop(wrapRef, (paths, cx, cy) => {
    const p = propsRef.current;
    const wrap = wrapRef.current;
    if (!wrap || paths.length === 0) return;
    const rect = wrap.getBoundingClientRect();
    const t = Math.min(Math.max(0, xToTime(cx - rect.left, p.viewStart, p.pxPerSec)), p.duration);
    const lane = laneIndexAt(cy - rect.top, wrap.clientHeight, rootUnit(), p.tracks.length);
    const track = lane >= 0 && lane < p.tracks.length ? p.tracks[lane] : p.tracks[0];
    if (!track) return;
    p.onFilesDrop(paths, track.id, t);
  });

  const canvasWidth = canvasRef.current?.clientWidth ?? 0;
  const zoomMin = canvasWidth > 0 && props.duration > 0 ? canvasWidth / props.duration : 1;

  return (
    <>
      <div className="timeline-row">
        <TrackHeaders
          t={props.t}
          tracks={props.tracks}
          onAddTrack={props.onAddTrack}
          onDeleteTrack={props.onDeleteTrack}
          onTrackReorder={props.onTrackReorder}
        />
        <div className="timeline-wrap" ref={wrapRef}>
          <canvas
            ref={canvasRef}
            onMouseDown={onMouseDown}
            onMouseMove={onMouseMove}
            onMouseUp={onMouseUp}
            onMouseLeave={onMouseUp}
            onDoubleClick={onDoubleClick}
            onDragOver={onDragOver}
            onDrop={onDrop}
          />
        </div>
      </div>
      <OverviewStrip
        canvasRef={ovRef}
        duration={props.duration}
        pxPerSec={props.pxPerSec}
        viewStart={props.viewStart}
        width={canvasWidth}
        onSeekCenter={(t) => {
          const w = canvasWidth || 1;
          const pps = props.pxPerSec;
          props.onViewChange(clamp(t - w / pps / 2, pps, w), pps);
        }}
      />
      <ScrollBar
        trackRef={trackRef}
        thumbRef={thumbRef}
        onGrab={onBarPointerDown}
        onMove={onBarPointerMove}
        onRelease={onBarPointerUp}
      />
      <ZoomControl
        t={props.t}
        pxPerSec={props.pxPerSec}
        min={zoomMin}
        max={500}
        onChange={(pps) => {
          const w = canvasWidth || 1;
          props.onViewChange(clamp(props.viewStart, pps, w), pps);
        }}
      />
    </>
  );
}
