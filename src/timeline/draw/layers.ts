import type { Clip, FlagDef, Marker, Track, TranscriptSegment } from "../../types";
import { fmtShort } from "../../time";
import {
  DYN_FLOOR,
  hexToRgb,
  laneBottom,
  laneTop,
  TICK_STEPS,
  timeToX,
  type TimelineLayout,
} from "../geometry";
import type { HeatCache, HeatColors, HeatStyle, LaneHeatItem } from "../heat";
import type { Drag } from "../interaction";
import { T, roundRect } from "../theme";

export interface Scene {
  w: number;
  h: number;
  u: number;
  viewStart: number;
  pxPerSec: number;
  currentTime: number;
  duration: number;
  markers: Marker[];
  clips: Clip[];
  flags: Map<string, FlagDef>;
  selectedMarkerId: string | null;
  selectedItemId: string | null;
  inPoint: number | null;
  outPoint: number | null;
  highlights: { start: number; end: number }[];
  transcript: TranscriptSegment[];
  tracks: Track[];
  showFlags: boolean;
  showApm: boolean;
  showMic: boolean;
  showDynamic: boolean;
  showHighlights: boolean;
  showTranscript: boolean;
  showClips: boolean;
  heatStyle: HeatStyle;
  heatOpacity: number;
  colors: HeatColors;
  heat: HeatCache;
  laneHeat: LaneHeatItem[];
  drag: Drag;
}

const dragShift = (drag: Drag, mode: "clip" | "hl", key: string | number): number => {
  if (!drag || drag.mode !== mode) return 0;
  if (mode === "clip" && (drag as { id?: string }).id === key) return (drag as { delta: number }).delta;
  if (mode === "hl" && (drag as { index?: number }).index === key) return (drag as { delta: number }).delta;
  return 0;
};

export const drawRuler = (ctx: CanvasRenderingContext2D, lay: TimelineLayout, s: Scene) => {
  const { w, u, viewStart, pxPerSec, duration } = s;
  ctx.fillStyle = T.rulerBg;
  ctx.fillRect(0, 0, w, lay.rulerH);
  ctx.strokeStyle = T.grid;
  ctx.lineWidth = u;
  ctx.beginPath();
  ctx.moveTo(0, lay.rulerH - u);
  ctx.lineTo(w, lay.rulerH - u);
  ctx.stroke();
  const step = TICK_STEPS.find((st) => st * pxPerSec >= 90 * u) ?? 3600;
  const minor = step / 5;
  if (minor * pxPerSec >= 14 * u) {
    for (let t = Math.floor(viewStart / minor) * minor; t <= viewStart + w / pxPerSec; t += minor) {
      if (t < 0 || t > duration) continue;
      const x = timeToX(t, viewStart, pxPerSec);
      ctx.fillRect(x, lay.rulerH - 5 * u, u, 5 * u);
    }
  }
  ctx.font = `${(11 * u).toFixed(2)}px sans-serif`;
  ctx.fillStyle = T.dim;
  for (let t = Math.floor(viewStart / step) * step; t <= viewStart + w / pxPerSec; t += step) {
    if (t < 0 || t > duration) continue;
    const x = timeToX(t, viewStart, pxPerSec);
    ctx.fillRect(x, lay.rulerH - 10 * u, u, 10 * u);
    ctx.fillText(fmtShort(t), x + 4 * u, 12 * u);
  }
};

export const drawLanes = (ctx: CanvasRenderingContext2D, lay: TimelineLayout, s: Scene) => {
  const { w, h, u, tracks } = s;
  for (let i = 0; i < lay.lanes; i++) {
    const top = laneTop(lay, i);
    ctx.fillStyle = i % 2 ? T.laneA : T.laneB;
    ctx.fillRect(0, top, w, lay.laneH);
    ctx.strokeStyle = T.grid;
    ctx.lineWidth = u;
    ctx.beginPath();
    ctx.moveTo(0, top + u);
    ctx.lineTo(w, top + u);
    ctx.stroke();
    if (i === 0 && tracks.length > 1) {
      for (const y of [lay.subTop, lay.hlTop, lay.clipTop]) {
        ctx.beginPath();
        ctx.moveTo(0, y);
        ctx.lineTo(w, y);
        ctx.stroke();
      }
    }
  }
  const tail = lay.rulerH + lay.lanes * lay.laneH;
  if (tail < h) {
    ctx.fillStyle = T.bg;
    ctx.fillRect(0, tail, w, h - tail);
  }
};

export const drawSelection = (ctx: CanvasRenderingContext2D, lay: TimelineLayout, s: Scene) => {
  const { w, h, u, viewStart, pxPerSec, inPoint, outPoint } = s;
  const xOf = (t: number) => timeToX(t, viewStart, pxPerSec);
  if (inPoint !== null && outPoint !== null && outPoint > inPoint) {
    ctx.fillStyle = T.selFill;
    ctx.fillRect(xOf(inPoint), lay.rulerH, xOf(outPoint) - xOf(inPoint), h - lay.rulerH);
  }
  const handle = (t: number | null, color: string, label: string) => {
    if (t === null) return;
    const x = xOf(t);
    if (x < -2 * u || x > w + 2 * u) return;
    ctx.strokeStyle = color;
    ctx.lineWidth = 2 * u;
    ctx.beginPath();
    ctx.moveTo(x, lay.rulerH);
    ctx.lineTo(x, h);
    ctx.stroke();
    ctx.lineWidth = u;
    ctx.fillStyle = color;
    roundRect(ctx, x + 3 * u, lay.rulerH + 3 * u, 26 * u, 14 * u, 4 * u);
    ctx.fill();
    ctx.fillStyle = T.bg;
    ctx.font = `bold ${(9 * u).toFixed(2)}px sans-serif`;
    ctx.fillText(label, x + 7 * u, lay.rulerH + 13 * u);
  };
  handle(inPoint, T.selIn, "IN");
  handle(outPoint, T.selOut, "OUT");
};

export const drawHeat = (ctx: CanvasRenderingContext2D, lay: TimelineLayout, s: Scene) => {
  const { w, u, viewStart, pxPerSec, heatStyle, heatOpacity, colors, heat, laneHeat } = s;
  const base = lay.subTop;
  const height = Math.max(4 * u, base - lay.rulerH);
  const colPx = 4 * u;
  const barW = colPx;
  const series = (values: Float32Array, peak: number, color: string, floor: number, from: number, span: number) => {
    if (peak <= 0) return;
    const rgb = hexToRgb(color);
    const levelOf = (t: number) => {
      const v = values[Math.floor((t * pxPerSec) / colPx)] ?? 0;
      return Math.min(1, Math.max(0, (v / peak - floor) / (1 - floor) || 0));
    };
    if (heatStyle === "curve" || heatStyle === "filled") {
      ctx.beginPath();
      for (let x = 0; x < w; x += 2) {
        const y = from - levelOf(viewStart + x / pxPerSec) * span;
        if (x === 0) ctx.moveTo(x, from);
        ctx.lineTo(x, y);
      }
      ctx.lineTo(w, from);
      if (heatStyle === "filled") {
        ctx.fillStyle = `rgba(${rgb}, ${(heatOpacity * 0.35).toFixed(3)})`;
        ctx.fill();
      } else {
        ctx.strokeStyle = `rgba(${rgb}, ${(heatOpacity * 0.85).toFixed(3)})`;
        ctx.lineWidth = u;
        ctx.stroke();
      }
      return;
    }
    for (let x = 0; x < w; x += barW) {
      const barH = levelOf(viewStart + x / pxPerSec) * span;
      if (barH > 0.5) {
        ctx.fillStyle = `rgba(${rgb}, ${(heatOpacity * 0.75).toFixed(3)})`;
        ctx.fillRect(x, from - barH, barW - u, barH);
      }
    }
  };
  if (s.showDynamic) series(heat.dyn, heat.peakDyn, colors.dyn, DYN_FLOOR, base, height);
  if (s.showMic) series(heat.mic, heat.peakMic, colors.mic, 0, base, height);
  if (s.showApm) series(heat.apm, heat.peakApm, colors.apm, 0, base, height);
  s.tracks.slice(1).forEach((track, i) => {
    const lane = laneHeat[i];
    if (!lane || track.muted) return;
    const rgb = hexToRgb(track.kind === "audio" ? colors.mic : colors.dyn);
    const laneBase = laneBottom(lay, i + 1);
    const span = Math.max(4 * u, lay.laneH * 0.8);
    for (let x = 0; x < w; x += barW) {
      const v = lane.values[Math.floor(((viewStart + x / pxPerSec) * pxPerSec) / colPx)] ?? 0;
      const barH = Math.min(1, v / (lane.peak || 1)) * span;
      if (barH > 0.5) {
        ctx.fillStyle = `rgba(${rgb}, 0.4)`;
        ctx.fillRect(x, laneBase - barH - 2 * u, barW - u, barH);
      }
    }
  });
};

const itemColors = (kind: string): [string, string] => T.item[kind] ?? T.item.overlay;

export const drawItems = (ctx: CanvasRenderingContext2D, lay: TimelineLayout, s: Scene) => {
  const { w, u, viewStart, pxPerSec, tracks, selectedItemId } = s;
  tracks.forEach((track, lane) => {
    const top = laneTop(lay, lane);
    const bottom = lane === 0 ? lay.subTop : laneBottom(lay, lane);
    const pad = Math.max(2 * u, Math.min(5 * u, (bottom - top) * 0.16));
    for (const item of track.items ?? []) {
      const x1 = timeToX(item.start, viewStart, pxPerSec);
      const x2 = timeToX(item.end, viewStart, pxPerSec);
      if (x2 < 0 || x1 > w) continue;
      const bw = Math.max(2 * u, x2 - x1);
      const [fill, border] = itemColors(item.kind);
      const sel = selectedItemId === item.id;
      ctx.fillStyle = fill;
      roundRect(ctx, x1, top + pad, bw, bottom - top - pad * 2, 4 * u);
      ctx.fill();
      ctx.strokeStyle = sel ? T.selected : border;
      ctx.lineWidth = sel ? 2 * u : u;
      ctx.stroke();
      if (bw > 42 * u) {
        ctx.fillStyle = T.text;
        ctx.font = `${(11 * u).toFixed(2)}px sans-serif`;
        const label = item.kind === "text" ? item.text ?? "T" : item.source.split(/[\\/]/).pop() ?? "";
        ctx.fillText(label, x1 + 5 * u, top + pad + 13 * u, bw - 10 * u);
      }
    }
  });
};

export const drawBands = (ctx: CanvasRenderingContext2D, lay: TimelineLayout, s: Scene) => {
  const { w, u, viewStart, pxPerSec, highlights, transcript, clips, drag } = s;
  const xOf = (t: number) => timeToX(t, viewStart, pxPerSec);
  const pill = (x1: number, x2: number, top: number, fill: string, border: string, label?: string) => {
    const bw = Math.max(3 * u, x2 - x1);
    ctx.fillStyle = fill;
    roundRect(ctx, x1, top + 2 * u, bw, lay.clipBand - 4 * u, 4 * u);
    ctx.fill();
    ctx.strokeStyle = border;
    ctx.lineWidth = u;
    ctx.stroke();
    if (label && bw > 46 * u) {
      ctx.fillStyle = T.text;
      ctx.font = `${(10 * u).toFixed(2)}px sans-serif`;
      ctx.fillText(label, x1 + 5 * u, top + lay.clipBand / 2 + 3 * u, bw - 10 * u);
    }
  };
  if (s.showTranscript) {
    for (const seg of transcript) {
      const x1 = xOf(seg.start);
      const x2 = xOf(seg.end);
      if (x2 < 0 || x1 > w) continue;
      pill(x1, x2, lay.subTop, T.subFill, T.subBorder, seg.text);
    }
  }
  if (s.showHighlights) {
    for (const [i, hl] of highlights.entries()) {
      if (!Number.isFinite(hl.start) || !Number.isFinite(hl.end)) continue;
      const x1 = xOf(hl.start + dragShift(drag, "hl", i));
      const x2 = xOf(hl.end + dragShift(drag, "hl", i));
      if (x2 < 0 || x1 > w) continue;
      pill(x1, x2, lay.hlTop, T.hlFill, T.hlBorder);
    }
  }
  if (s.showClips) {
    for (const clip of clips) {
      const shift = dragShift(drag, "clip", clip.id);
      const x1 = xOf(clip.in + shift);
      const x2 = xOf(clip.out + shift);
      if (x2 < 0 || x1 > w) continue;
      pill(x1, x2, lay.clipTop, clip.enabled ? T.clipFill : T.clipOffFill, clip.enabled ? T.clipBorder : T.clipOffBorder, clip.name);
    }
  }
};

export const drawFlags = (ctx: CanvasRenderingContext2D, lay: TimelineLayout, s: Scene) => {
  const { w, h, u, viewStart, pxPerSec, markers, flags, selectedMarkerId, showFlags, drag } = s;
  if (!showFlags) return;
  ctx.font = `${(14 * u).toFixed(2)}px sans-serif`;
  for (const marker of markers) {
    const t = drag && drag.mode === "marker" && drag.id === marker.id ? drag.t : marker.t;
    const x = timeToX(t, viewStart, pxPerSec);
    if (x < -20 * u || x > w + 20 * u) continue;
    const selected = marker.id === selectedMarkerId;
    ctx.strokeStyle = selected ? T.selected : "rgba(252,165,165,0.75)";
    ctx.lineWidth = selected ? 2 * u : u;
    ctx.beginPath();
    ctx.moveTo(x, lay.rulerH);
    ctx.lineTo(x, h);
    ctx.stroke();
    const flag = flags.get(marker.flag);
    ctx.fillStyle = selected ? "#fde68a" : "#fca5a5";
    ctx.fillText(flag?.emoji ?? "❓", x - 7 * u, lay.rulerH - 8 * u);
  }
};

export const drawPlayhead = (ctx: CanvasRenderingContext2D, _lay: TimelineLayout, s: Scene) => {
  const { w, h, u, viewStart, pxPerSec, currentTime } = s;
  const x = timeToX(currentTime, viewStart, pxPerSec);
  if (x < -20 * u || x > w + 20 * u) return;
  ctx.strokeStyle = T.playhead;
  ctx.lineWidth = 2 * u;
  ctx.beginPath();
  ctx.moveTo(x, 0);
  ctx.lineTo(x, h);
  ctx.stroke();
  ctx.lineWidth = u;
  const label = fmtShort(currentTime);
  ctx.font = `bold ${(11 * u).toFixed(2)}px sans-serif`;
  const tw = ctx.measureText(label).width + 10 * u;
  const bx = Math.min(Math.max(0, x + 5 * u), w - tw);
  ctx.fillStyle = T.playhead;
  roundRect(ctx, bx, 3 * u, tw, 16 * u, 4 * u);
  ctx.fill();
  ctx.fillStyle = T.bg;
  ctx.fillText(label, bx + 5 * u, 15 * u);
};
