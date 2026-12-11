import { useEffect, useRef } from "react";
import type {
  ApmSample,
  Clip,
  DynSample,
  FlagDef,
  Marker,
  MicSample,
  Track,
  TrackItem,
  TrackSample,
  TranscriptSegment,
} from "./types";
import { fmtShort } from "./time";
interface Props {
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
  heatStyle: HeatStyle;
  heatOpacity: number;
  colors: HeatColors;
  onSelectMarker: (id: string | null) => void;
  selectedItemId: string | null;
  onSelectItem: (trackId: string, itemId: string | null) => void;
  onAssetDrop: (trackId: string, kind: "image" | "audio", name: string, t: number) => void;
  onAddTextItem: (trackId: string, t: number) => void;
}
const TICK_STEPS = [0.1, 0.2, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1800, 3600];
const rootUnit = () =>
  (parseFloat(getComputedStyle(document.documentElement).fontSize) || 16) / 16;
const timelineLayout = (h: number, u: number, laneCount: number) => {
  const rulerH = 26 * u;
  const clipBand = 32 * u;
  const clipTop = h - clipBand - 2;
  const mid = h * 0.5;
  const lanes = Math.max(1, laneCount);
  return {
    rulerH,
    clipBand,
    clipTop,
    mid,
    lanes,
    laneH: (h - mid) / lanes,
    subsTop: rulerH,
    subsBottom: mid,
  };
};
export const hexToRgb = (hex: string): string => {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return "255, 255, 255";
  const n = parseInt(m[1], 16);
  return `${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}`;
};
const DYN_FLOOR = 0.003;
type Drag =
  | { mode: "pan"; startX: number; startView: number }
  | { mode: "marker"; id: string; t: number }
  | { mode: "clip"; id: string; grabT: number; in: number; out: number; delta: number }
  | { mode: "edge"; which: "in" | "out"; t: number }
  | { mode: "hl"; index: number; grabT: number; start: number; end: number; delta: number }
  | { mode: "scrub" }
  | null;
export type HeatStyle = "bars" | "curve" | "filled";
export interface HeatColors {
  flags: string;
  apm: string;
  mic: string;
  dyn: string;
}
interface HeatCache {
  pxPerSec: number;
  duration: number;
  colPx: number;
  apmSrc: ApmSample[];
  micSrc: MicSample[];
  dynSrc: DynSample[];
  apm: Float32Array;
  mic: Float32Array;
  dyn: Float32Array;
  peakApm: number;
  peakMic: number;
  peakDyn: number;
}
interface LaneHeatItem {
  id: string;
  values: Float32Array;
  peak: number;
}
interface LaneHeatCache {
  pxPerSec: number;
  duration: number;
  colPx: number;
  src: Record<string, TrackSample[]>;
  tracks: Track[];
  items: LaneHeatItem[];
}
export default function Timeline(props: Props) {
  const wrapRef = useRef<HTMLDivElement>(null);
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
  const buildHeat = (
    pxPerSec: number,
    duration: number,
    colPx: number,
    apmSrc: ApmSample[],
    micSrc: MicSample[],
    dynSrc: DynSample[],
  ): HeatCache => {
    const bucket = colPx / pxPerSec;
    const cols = Math.max(1, Math.ceil(duration / bucket) + 2);
    const apm = new Float32Array(cols);
    const mic = new Float32Array(cols);
    const dyn = new Float32Array(cols);
    let peakApm = 0;
    let peakMic = 0;
    let peakDyn = 0;
    let ai = 0;
    for (let k = 0; k < cols; k++) {
      const ta = k * bucket;
      const tb = ta + bucket;
      while (ai < apmSrc.length && apmSrc[ai].t + 1 <= ta) ai++;
      let weighted = 0;
      for (let j = ai; j < apmSrc.length && apmSrc[j].t < tb; j++) {
        const overlap = Math.min(tb, apmSrc[j].t + 1) - Math.max(ta, apmSrc[j].t);
        if (overlap > 0) weighted += apmSrc[j].n * overlap;
      }
      const av = weighted / bucket;
      apm[k] = av;
      if (av > peakApm) peakApm = av;
    }
    let mi = 0;
    for (let k = 0; k < cols; k++) {
      const ta = k * bucket;
      const tb = ta + bucket;
      while (mi < micSrc.length && micSrc[mi].t + 1 <= ta) mi++;
      let weighted = 0;
      let covered = 0;
      for (let j = mi; j < micSrc.length && micSrc[j].t < tb; j++) {
        const overlap = Math.min(tb, micSrc[j].t + 1) - Math.max(ta, micSrc[j].t);
        if (overlap > 0) {
          weighted += micSrc[j].l * overlap;
          covered += overlap;
        }
      }
      const mv = covered > 0 ? weighted / covered : 0;
      mic[k] = mv;
      if (mv > peakMic) peakMic = mv;
    }
    const spanEnd = (j: number) =>
      j + 1 < dynSrc.length ? dynSrc[j + 1].t : dynSrc[j].t + 1;
    let di = 0;
    for (let k = 0; k < cols; k++) {
      const ta = k * bucket;
      const tb = ta + bucket;
      while (di < dynSrc.length && spanEnd(di) <= ta) di++;
      let weighted = 0;
      let covered = 0;
      for (let j = di; j < dynSrc.length; j++) {
        const t0 = dynSrc[j].t;
        const t1 = spanEnd(j);
        if (t0 >= tb) break;
        const overlap = Math.min(tb, t1) - Math.max(ta, t0);
        if (overlap > 0) {
          weighted += dynSrc[j].d * overlap;
          covered += overlap;
        }
      }
      const dv = covered > 0 ? weighted / covered : 0;
      dyn[k] = dv;
      if (dv > peakDyn) peakDyn = dv;
    }
    return {
      pxPerSec,
      duration,
      colPx,
      apmSrc,
      micSrc,
      dynSrc,
      apm,
      mic,
      dyn,
      peakApm,
      peakMic,
      peakDyn,
    };
  };
  const buildLaneHeat = (
    pxPerSec: number,
    duration: number,
    colPx: number,
    src: TrackSample[],
  ): { values: Float32Array; peak: number } => {
    const bucket = colPx / pxPerSec;
    const cols = Math.max(1, Math.ceil(duration / bucket) + 2);
    const values = new Float32Array(cols);
    let peak = 0;
    const spanEnd = (j: number) => (j + 1 < src.length ? src[j + 1].t : src[j].t + 1);
    let i = 0;
    for (let k = 0; k < cols; k++) {
      const ta = k * bucket;
      const tb = ta + bucket;
      while (i < src.length && spanEnd(i) <= ta) i++;
      let weighted = 0;
      let covered = 0;
      for (let j = i; j < src.length; j++) {
        const t0 = src[j].t;
        const t1 = spanEnd(j);
        if (t0 >= tb) break;
        const overlap = Math.min(tb, t1) - Math.max(ta, t0);
        if (overlap > 0) {
          weighted += src[j].v * overlap;
          covered += overlap;
        }
      }
      const v = covered > 0 ? weighted / covered : 0;
      values[k] = v;
      if (v > peak) peak = v;
    }
    return { values, peak };
  };
  const clampView = (vs: number, pps: number, width: number): number => {
    const max = Math.max(0, propsRef.current.duration - width / pps);
    return Math.min(Math.max(0, vs), max);
  };
  const draw = () => {
    const canvas = canvasRef.current;
    const wrap = wrapRef.current;
    if (!canvas || !wrap) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const { currentTime, viewStart, pxPerSec, markers, clips, flags, selectedMarkerId, selectedItemId } =
      propsRef.current;
    const {
      inPoint,
      outPoint,
      duration,
      apm,
      mic,
      dynamic,
      highlights,
      transcript,
      showFlags,
      showApm,
      showMic,
      showDynamic,
      showHighlights,
      showTranscript,
      showClips,
      tracks,
      trackSamples,
      heatStyle,
      heatOpacity,
      colors,
    } = propsRef.current;
    const dpr = window.devicePixelRatio || 1;
    const w = wrap.clientWidth;
    const h = wrap.clientHeight;
    const u = rootUnit();
    const lay = timelineLayout(h, u, tracks.length);
    const RULER_H = lay.rulerH;
    const CLIP_BAND = lay.clipBand;
    const MIN_TICK_PX = 80 * u;
    const APM_COL_PX = 4 * u;
    const laneBottom = (i: number) => (i === lay.lanes - 1 ? h : lay.mid + (i + 1) * lay.laneH);
    const laneTop = (i: number) => lay.mid + i * lay.laneH;
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    const timeToX = (t: number) => (t - viewStart) * pxPerSec;
    const viewEnd = viewStart + w / pxPerSec;
    ctx.fillStyle = "#10141b";
    ctx.fillRect(0, 0, w, h);
    ctx.fillStyle = "#171c26";
    ctx.fillRect(0, 0, w, RULER_H);
    const step = TICK_STEPS.find((s) => s * pxPerSec >= MIN_TICK_PX) ?? 3600;
    ctx.font = `${(11 * u).toFixed(2)}px sans-serif`;
    for (let t = Math.ceil(viewStart / step) * step; t <= viewEnd; t += step) {
      const x = timeToX(t);
      ctx.strokeStyle = "#242c3b";
      ctx.beginPath();
      ctx.moveTo(x, RULER_H);
      ctx.lineTo(x, h);
      ctx.stroke();
      ctx.fillStyle = "#8b98ad";
      ctx.fillText(fmtShort(t), x + 4, 16);
    }
    const edgeBottom = lay.clipTop;
    const drag = dragRef.current;
    if (inPoint !== null && outPoint !== null && outPoint > inPoint) {
      const x1 = timeToX(inPoint);
      const x2 = timeToX(outPoint);
      ctx.fillStyle = "rgba(56,189,248,0.16)";
      ctx.fillRect(x1, RULER_H, x2 - x1, h - RULER_H);
    }
    const drawEdge = (t: number | null, color: string, label: string) => {
      if (t === null) return;
      const x = timeToX(t);
      if (x < -2 || x > w + 2) return;
      ctx.strokeStyle = color;
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.moveTo(x, RULER_H);
      ctx.lineTo(x, h);
      ctx.stroke();
      ctx.lineWidth = u;
      ctx.fillStyle = color;
      ctx.font = `bold ${(10 * u).toFixed(2)}px sans-serif`;
      ctx.fillText(label, x + 3 * u, RULER_H + 11 * u);
    };
    drawEdge(
      drag && drag.mode === "edge" && drag.which === "in" ? drag.t : inPoint,
      "#38bdf8",
      "IN",
    );
    drawEdge(
      drag && drag.mode === "edge" && drag.which === "out" ? drag.t : outPoint,
      "#fbbf24",
      "OUT",
    );
    const clipTop = lay.clipTop;
    const drawTrack = (
      values: Float32Array,
      peak: number,
      color: string,
      floor: number,
      base: number,
      peakH: number,
    ) => {
      if (peak <= 0) return;
      const rgb = hexToRgb(color);
      const pts: Array<[number, number]> = [];
      const startK = Math.max(0, Math.floor((viewStart * pxPerSec) / APM_COL_PX));
      const endK = Math.min(values.length - 1, Math.ceil((viewEnd * pxPerSec) / APM_COL_PX));
      for (let k = startK; k <= endK; k++) {
        const v = values[k];
        if (v <= 0 || v < floor) continue;
        const level = v / peak;
        const x = k * APM_COL_PX - viewStart * pxPerSec;
        const barH = Math.max(2, level * peakH);
        if (heatStyle === "bars") {
          ctx.fillStyle = `rgba(${rgb}, ${(heatOpacity * (0.2 + 0.75 * level)).toFixed(3)})`;
          ctx.fillRect(x, base - barH, APM_COL_PX - 1, barH);
        } else {
          pts.push([x + APM_COL_PX / 2, base - barH]);
        }
      }
      if (heatStyle === "bars" || pts.length === 0) return;
      ctx.beginPath();
      ctx.moveTo(pts[0][0], base);
      for (const [x, y] of pts) ctx.lineTo(x, y);
      ctx.lineTo(pts[pts.length - 1][0], base);
      if (heatStyle === "filled") {
        ctx.closePath();
        ctx.fillStyle = `rgba(${rgb}, ${(heatOpacity * 0.45).toFixed(3)})`;
        ctx.fill();
        ctx.beginPath();
        ctx.moveTo(pts[0][0], pts[0][1]);
        for (const [x, y] of pts) ctx.lineTo(x, y);
        ctx.strokeStyle = `rgba(${rgb}, ${(heatOpacity * 0.9).toFixed(3)})`;
      } else {
        ctx.strokeStyle = `rgba(${rgb}, ${(heatOpacity * 0.85).toFixed(3)})`;
      }
      ctx.lineWidth = 1.5;
      ctx.stroke();
      ctx.lineWidth = u;
    };
    const cached = heatRef.current;
    const heat =
      cached &&
      cached.pxPerSec === pxPerSec &&
      cached.duration === duration &&
      cached.colPx === APM_COL_PX &&
      cached.apmSrc === apm &&
      cached.micSrc === mic &&
      cached.dynSrc === dynamic
        ? cached
        : buildHeat(pxPerSec, duration, APM_COL_PX, apm, mic, dynamic);
    heatRef.current = heat;
    const primaryBase = laneBottom(0);
    if (showDynamic)
      drawTrack(heat.dyn, heat.peakDyn, colors.dyn, DYN_FLOOR, primaryBase, lay.laneH);
    if (showMic) drawTrack(heat.mic, heat.peakMic, colors.mic, 0, primaryBase, lay.laneH);
    if (showApm) drawTrack(heat.apm, heat.peakApm, colors.apm, 0, primaryBase, lay.laneH);
    const laneTracks = tracks.slice(1);
    const laneCache = lanesRef.current;
    const laneHeat =
      laneCache &&
      laneCache.pxPerSec === pxPerSec &&
      laneCache.duration === duration &&
      laneCache.colPx === APM_COL_PX &&
      laneCache.src === trackSamples &&
      laneCache.tracks === tracks
        ? laneCache.items
        : laneTracks.map((track) => ({
            id: track.id,
            ...buildLaneHeat(pxPerSec, duration, APM_COL_PX, trackSamples[track.id] ?? []),
          }));
    lanesRef.current = {
      pxPerSec,
      duration,
      colPx: APM_COL_PX,
      src: trackSamples,
      tracks,
      items: laneHeat,
    };
    laneTracks.forEach((track, i) => {
      const lane = laneHeat[i];
      const color = track.muted
        ? "#64748b"
        : track.kind === "video"
          ? colors.dyn
          : colors.mic;
      if (lane) drawTrack(lane.values, lane.peak, color, 0, laneBottom(i + 1), lay.laneH);
      ctx.fillStyle = track.muted ? "rgba(100,116,139,0.9)" : "rgba(148,163,184,0.9)";
      ctx.font = `${(11 * u).toFixed(2)}px sans-serif`;
      ctx.fillText(track.name, 4 * u, laneTop(i + 1) + 13 * u);
    });
    const drawItemSpans = (track: Track, laneIdx: number) => {
      const top = laneTop(laneIdx);
      const bottom = laneBottom(laneIdx);
      for (const item of track.items ?? []) {
        const x1 = (item.start - viewStart) * pxPerSec;
        const x2 = (item.end - viewStart) * pxPerSec;
        if (x2 < 0 || x1 > w) continue;
        const sel = item.id === selectedItemId;
        const bw = Math.max(2 * u, x2 - x1);
        const by = top + 3 * u;
        const bh = Math.max(2 * u, bottom - top - 6 * u);
        ctx.fillStyle = sel
          ? "rgba(56,189,248,0.45)"
          : item.kind === "text"
            ? "rgba(148,163,184,0.3)"
            : item.kind === "audio"
              ? "rgba(251,191,36,0.3)"
              : "rgba(45,212,191,0.3)";
        ctx.fillRect(x1, by, bw, bh);
        ctx.strokeStyle = sel ? "#38bdf8" : "rgba(148,163,184,0.55)";
        ctx.lineWidth = 1 * u;
        ctx.strokeRect(x1, by, bw, bh);
        if (bw > 24 * u) {
          ctx.fillStyle = "rgba(226,232,240,0.9)";
          ctx.font = `${(10 * u).toFixed(2)}px sans-serif`;
          const label =
            item.kind === "text" ? item.text : (item.source.split("/").pop() ?? "");
          ctx.fillText(label, x1 + 4 * u, by + 12 * u);
        }
      }
    };
    if (tracks[0]) drawItemSpans(tracks[0], 0);
    laneTracks.forEach((track, i) => drawItemSpans(track, i + 1));
    if (showTranscript && transcript.length > 0) {
      const bandTop = lay.subsTop;
      const bandH = Math.max(0, lay.subsBottom - bandTop);
      const lineH = 13 * u;
      const maxRows = Math.max(1, Math.floor(bandH / lineH));
      const pad = 3 * u;
      ctx.font = `${(11 * u).toFixed(2)}px sans-serif`;
      const charW = ctx.measureText("M").width;
      const wrapRows = (text: string, maxW: number): string[] => {
        const rows: string[] = [];
        let line = "";
        const push = () => {
          if (line) rows.push(line);
          line = "";
        };
        for (const word of text.split(/\s+/).filter(Boolean)) {
          if (line && ctx.measureText(line + " " + word).width <= maxW) {
            line += " " + word;
            continue;
          }
          if (line) push();
          if (ctx.measureText(word).width <= maxW) {
            line = word;
            continue;
          }
          let chunk = "";
          for (const ch of word) {
            if (chunk && ctx.measureText(chunk + ch).width > maxW) {
              rows.push(chunk);
              chunk = ch;
            } else {
              chunk += ch;
            }
          }
          line = chunk;
        }
        push();
        return rows;
      };
      ctx.save();
      ctx.beginPath();
      ctx.rect(0, bandTop, w, bandH);
      ctx.clip();
      for (const seg of transcript) {
        const x1 = timeToX(seg.start);
        const x2 = timeToX(seg.end);
        if (x2 < 0 || x1 > w || bandH <= 0) continue;
        const bw = x2 - x1;
        ctx.fillStyle = "rgba(139,152,173,0.12)";
        ctx.fillRect(x1, bandTop, bw, bandH);
        ctx.strokeStyle = "rgba(139,152,173,0.35)";
        ctx.lineWidth = u;
        ctx.strokeRect(x1, bandTop, bw, bandH);
        const innerW = bw - pad * 2;
        const rowChars = Math.floor(innerW / charW);
        if (rowChars < 1) continue;
        const full = wrapRows(seg.text, innerW);
        const rows =
          full.length <= maxRows
            ? full
            : rowChars >= 4
              ? full.slice(0, maxRows)
              : [seg.text.trim()[0]];
        ctx.fillStyle = "#c8d2e0";
        for (let r = 0; r < rows.length; r++) {
          ctx.fillText(rows[r], x1 + pad, bandTop + lineH * r + 10 * u);
        }
      }
      ctx.restore();
      ctx.lineWidth = u;
    }
    if (showClips) for (const clip of clips) {
      const drag = dragRef.current;
      const shift = drag && drag.mode === "clip" && drag.id === clip.id ? drag.delta : 0;
      const x1 = timeToX(clip.in + shift);
      const x2 = timeToX(clip.out + shift);
      if (x2 < 0 || x1 > w) continue;
      ctx.fillStyle = clip.enabled ? "rgba(34,197,94,0.20)" : "rgba(120,130,145,0.14)";
      ctx.fillRect(x1, clipTop, Math.max(2 * u, x2 - x1), CLIP_BAND);
      ctx.strokeStyle = clip.enabled ? "#22c55e" : "#64748b";
      ctx.strokeRect(x1, clipTop, Math.max(2 * u, x2 - x1), CLIP_BAND);
      if (x2 - x1 > 60 * u) {
        ctx.fillStyle = "#a7f3d0";
        ctx.fillText(clip.name, x1 + 4 * u, clipTop + 14 * u);
      }
    }
    if (showHighlights) for (const [i, hl] of highlights.entries()) {
      const shift = drag && drag.mode === "hl" && drag.index === i ? drag.delta : 0;
      const hx1 = timeToX(hl.start + shift);
      const hx2 = timeToX(hl.end + shift);
      if (hx2 < 0 || hx1 > w) continue;
      ctx.fillStyle = "rgba(251,191,36,0.25)";
      ctx.fillRect(hx1, edgeBottom, Math.max(2 * u, hx2 - hx1), CLIP_BAND);
      ctx.strokeStyle = "rgba(251,191,36,0.85)";
      ctx.lineWidth = u;
      ctx.strokeRect(hx1, edgeBottom, Math.max(2 * u, hx2 - hx1), CLIP_BAND);
    }
    ctx.font = `${(15 * u).toFixed(2)}px sans-serif`;
    if (showFlags) {
      for (const marker of markers) {
        const drag = dragRef.current;
        const t =
          drag && drag.mode === "marker" && drag.id === marker.id ? drag.t : marker.t;
        const x = timeToX(t);
        if (x < -20 * u || x > w + 20 * u) continue;
        const selected = marker.id === selectedMarkerId;
        ctx.strokeStyle = selected ? "#f59e0b" : colors.flags;
        ctx.lineWidth = selected ? 2 * u : u;
        ctx.beginPath();
        ctx.moveTo(x, RULER_H);
        ctx.lineTo(x, h);
        ctx.stroke();
        ctx.lineWidth = u;
        const flag = flags.get(marker.flag);
        ctx.fillStyle = selected ? "#fde68a" : "#fca5a5";
        ctx.fillText(flag?.emoji ?? "❓", x - 7 * u, RULER_H + 16 * u);
      }
    }
    const px = timeToX(currentTime);
    if (px >= 0 && px <= w) {
      ctx.strokeStyle = "#f8fafc";
      ctx.beginPath();
      ctx.moveTo(px, 0);
      ctx.lineTo(px, h);
      ctx.stroke();
      ctx.fillStyle = "#f8fafc";
      ctx.beginPath();
      ctx.moveTo(px - 5 * u, 0);
      ctx.lineTo(px + 5 * u, 0);
      ctx.lineTo(px, 9 * u);
      ctx.closePath();
      ctx.fill();
    }
    const thumb = thumbRef.current;
    const track = trackRef.current;
    if (thumb && track && duration > 0) {
      const trackW = track.clientWidth;
      const viewLen = w / pxPerSec;
      const thumbW = Math.min(trackW, Math.max(24, (viewLen / duration) * trackW));
      const left = Math.min(trackW - thumbW, (viewStart / duration) * trackW);
      const root = document.documentElement;
      root.style.setProperty("--thumb-w", `${(thumbW / trackW) * 100}%`);
      root.style.setProperty("--thumb-left", `${(Math.max(0, left) / trackW) * 100}%`);
    }
  };
  drawRef.current = draw;
  useEffect(() => {
    document.documentElement.style.setProperty("--timeline-h", `${props.height}px`);
  }, [props.height]);
  useEffect(() => {
    draw();
  });
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const { currentTime, viewStart, pxPerSec } = props;
    const width = canvas.clientWidth;
    if (width <= 0 || props.duration <= 0) return;
    const viewEnd = viewStart + width / pxPerSec;
    if (currentTime >= viewStart && currentTime <= viewEnd) return;
    props.onViewChange(
      clampView(currentTime - width / pxPerSec / 4, pxPerSec, width),
      pxPerSec,
    );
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
        const cursorT = p.viewStart + x / p.pxPerSec;
        const factor = e.deltaY < 0 ? 1.25 : 0.8;
        const minPps = width / Math.max(1, p.duration);
        const pps = Math.min(Math.max(minPps, p.pxPerSec * factor), 500);
        const vs = clampView(cursorT - x / pps, pps, width);
        p.onViewChange(vs, pps);
        return;
      }
      const delta = (e.deltaX !== 0 ? e.deltaX : e.deltaY) * (e.deltaMode === 1 ? 40 : 1);
      p.onViewChange(
        clampView(p.viewStart + delta / p.pxPerSec, p.pxPerSec, width),
        p.pxPerSec,
      );
    };
    canvas.addEventListener("wheel", onWheel, { passive: false });
    return () => canvas.removeEventListener("wheel", onWheel);
  }, []);
  const hitMarker = (x: number): Marker | null => {
    const { markers, viewStart, pxPerSec, showFlags } = propsRef.current;
    if (!showFlags) return null;
    let best: Marker | null = null;
    let bestDist = 10;
    for (const marker of markers) {
      const dist = Math.abs((marker.t - viewStart) * pxPerSec - x);
      if (dist < bestDist) {
        best = marker;
        bestDist = dist;
      }
    }
    return best;
  };
  const hitClip = (x: number, y: number): Clip | null => {
    const canvas = canvasRef.current;
    const wrap = wrapRef.current;
    if (!canvas || !wrap) return null;
    const h = wrap.clientHeight;
    const u = rootUnit();
    const bandTop = h - 32 * u - 2 * u;
    if (y < bandTop) return null;
    const { clips, viewStart, pxPerSec, showClips } = propsRef.current;
    if (!showClips) return null;
    for (let i = clips.length - 1; i >= 0; i--) {
      const clip = clips[i];
      const x1 = (clip.in - viewStart) * pxPerSec;
      const x2 = (clip.out - viewStart) * pxPerSec;
      if (x >= x1 && x <= x2) return clip;
    }
    return null;
  };
  const hitHighlight = (x: number, y: number): number | null => {
    const canvas = canvasRef.current;
    const wrap = wrapRef.current;
    if (!canvas || !wrap) return null;
    const h = wrap.clientHeight;
    const u = rootUnit();
    const bandTop = h - 32 * u - 2 * u;
    if (y < bandTop) return null;
    const { highlights, viewStart, pxPerSec, showHighlights } = propsRef.current;
    if (!showHighlights) return null;
    for (let i = highlights.length - 1; i >= 0; i--) {
      const hl = highlights[i];
      const x1 = (hl.start - viewStart) * pxPerSec;
      const x2 = (hl.end - viewStart) * pxPerSec;
      if (x >= x1 && x <= x2) return i;
    }
    return null;
  };
  const hitItem = (x: number, y: number): { trackId: string; item: TrackItem } | null => {
    const wrap = wrapRef.current;
    if (!wrap) return null;
    const { tracks, viewStart, pxPerSec } = propsRef.current;
    const u = rootUnit();
    const lay = timelineLayout(wrap.clientHeight, u, tracks.length);
    const lane = Math.floor((y - lay.mid) / lay.laneH);
    if (lane < 0 || lane >= tracks.length) return null;
    const track = tracks[lane];
    for (const item of track.items ?? []) {
      const x1 = (item.start - viewStart) * pxPerSec;
      const x2 = (item.end - viewStart) * pxPerSec;
      if (x >= x1 && x <= x2) return { trackId: track.id, item };
    }
    return null;
  };
  const hitEdge = (x: number): "in" | "out" | null => {
    const { inPoint, outPoint, viewStart, pxPerSec } = propsRef.current;
    const near = (t: number | null) =>
      t !== null && Math.abs((t - viewStart) * pxPerSec - x) < 6;
    if (near(inPoint)) return "in";
    if (near(outPoint)) return "out";
    return null;
  };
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
    const t = Math.min(Math.max(0, p.viewStart + x / p.pxPerSec), p.duration);
    const edge = hitEdge(x);
    if (edge && !e.shiftKey && e.button === 0 && !p.markersLocked) {
      dragRef.current = { mode: "edge", which: edge, t };
      draw();
      return;
    }
    const hlIndex = hitHighlight(x, y);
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
    const clip = hitClip(x, y);
    if (clip && !e.shiftKey && e.button === 0 && !p.markersLocked) {
      dragRef.current = {
        mode: "clip",
        id: clip.id,
        grabT: t,
        in: clip.in,
        out: clip.out,
        delta: 0,
      };
      draw();
      return;
    }
    const marker = hitMarker(x);
    if (marker && !e.shiftKey && e.button === 0 && !p.markersLocked) {
      dragRef.current = { mode: "marker", id: marker.id, t: marker.t };
      p.onSelectMarker(marker.id);
      draw();
      return;
    }
    const itemHit = hitItem(x, y);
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
    const movable = hitClip(x, y) || hitMarker(x) || hitHighlight(x, y) !== null || hitEdge(x);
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
        drag.mode === "clip" ||
        drag.mode === "marker" ||
        drag.mode === "hl" ||
        drag.mode === "edge"
          ? "grabbing"
          : "crosshair";
    const p = propsRef.current;
    const x = mouseX(e);
    if (drag.mode === "marker") {
      drag.t = Math.min(Math.max(0, p.viewStart + x / p.pxPerSec), p.duration);
      draw();
    } else if (drag.mode === "clip") {
      const t = p.viewStart + x / p.pxPerSec;
      let delta = t - drag.grabT;
      delta = Math.max(delta, -drag.in);
      delta = Math.min(delta, Math.max(0, p.duration - drag.out));
      drag.delta = delta;
      draw();
    } else if (drag.mode === "edge") {
      drag.t = Math.min(Math.max(0, p.viewStart + x / p.pxPerSec), p.duration);
      draw();
    } else if (drag.mode === "hl") {
      const t = p.viewStart + x / p.pxPerSec;
      let delta = t - drag.grabT;
      delta = Math.max(delta, -drag.start);
      delta = Math.min(delta, Math.max(0, p.duration - drag.end));
      drag.delta = delta;
      draw();
    } else if (drag.mode === "pan") {
      const delta = e.clientX - drag.startX;
      p.onViewChange(clampView(drag.startView - delta / p.pxPerSec, p.pxPerSec, canvasRef.current!.clientWidth), p.pxPerSec);
    } else {
      p.onSeek(Math.min(Math.max(0, p.viewStart + x / p.pxPerSec), p.duration));
    }
  };
  const onMouseUp = (e: React.MouseEvent) => {
    const drag = dragRef.current;
    dragRef.current = null;
    if (drag && drag.mode === "marker") {
      propsRef.current.onMarkerMove(drag.id, drag.t);
    }
    if (drag && drag.mode === "edge") {
      propsRef.current.onEdgeMove(drag.which, drag.t);
    }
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
      p.onViewChange(
        clampView(frac * p.duration - viewLen / 2, p.pxPerSec, rect.width),
        p.pxPerSec,
      );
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
      clampView(d.startView + (dx * p.duration) / d.barW, p.pxPerSec, track.clientWidth),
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
    const t = Math.min(Math.max(0, p.viewStart + x / p.pxPerSec), p.duration);
    const wrap = wrapRef.current;
    if (!wrap) return;
    const u = rootUnit();
    const lay = timelineLayout(wrap.clientHeight, u, p.tracks.length);
    const lane = Math.floor((y - lay.mid) / lay.laneH);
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
  const onDrop = (e: React.DragEvent) => {
    const raw = e.dataTransfer.getData("application/x-leet-asset");
    if (!raw) return;
    e.preventDefault();
    let payload: { name: string; kind: string } | null = null;
    try {
      payload = JSON.parse(raw);
    } catch {
      return;
    }
    if (!payload || (payload.kind !== "image" && payload.kind !== "audio")) return;
    const p = propsRef.current;
    const x = e.clientX - e.currentTarget.getBoundingClientRect().left;
    const y = e.clientY - e.currentTarget.getBoundingClientRect().top;
    const t = Math.min(Math.max(0, p.viewStart + x / p.pxPerSec), p.duration);
    const u = rootUnit();
    const lay = timelineLayout(e.currentTarget.clientHeight, u, p.tracks.length);
    const lane = Math.floor((y - lay.mid) / lay.laneH);
    if (lane < 0 || lane >= p.tracks.length) return;
    const track = p.tracks[lane];
    if (track.kind !== (payload.kind === "audio" ? "audio" : "video")) return;
    p.onAssetDrop(track.id, payload.kind, payload.name, t);
  };
  return (
    <>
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
      <div
        className="timeline-scrollbar"
        ref={trackRef}
        onPointerDown={onBarPointerDown}
        onPointerMove={onBarPointerMove}
        onPointerUp={onBarPointerUp}
        onPointerCancel={onBarPointerUp}
      >
        <div className="timeline-scrollbar-thumb" ref={thumbRef} />
      </div>
    </>
  );
}
