import type { Clip, FlagDef, Marker, Track, TranscriptSegment } from "../types";
import { fmtShort } from "../time";
import {
  DYN_FLOOR,
  hexToRgb,
  laneBottom,
  laneTop,
  TICK_STEPS,
  timelineLayout,
  timeToX,
} from "./geometry";
import type { HeatCache, HeatColors, HeatStyle, LaneHeatItem } from "./heat";
import type { Drag } from "./interaction";

export interface DrawScene {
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

export function drawTimeline(ctx: CanvasRenderingContext2D, s: DrawScene) {
  const {
    w,
    h,
    u,
    viewStart,
    pxPerSec,
    currentTime,
    markers,
    clips,
    flags,
    selectedMarkerId,
    selectedItemId,
    inPoint,
    outPoint,
    highlights,
    transcript,
    tracks,
    showFlags,
    showApm,
    showMic,
    showDynamic,
    showHighlights,
    showTranscript,
    showClips,
    heatStyle,
    heatOpacity,
    colors,
    heat,
    laneHeat,
    drag,
  } = s;
  const lay = timelineLayout(h, u, tracks.length);
  const RULER_H = lay.rulerH;
  const CLIP_BAND = lay.clipBand;
  const MIN_TICK_PX = 80 * u;
  const APM_COL_PX = 4 * u;
  const viewEnd = viewStart + w / pxPerSec;
  const timeToXFixed = (t: number) => timeToX(t, viewStart, pxPerSec);

  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#10141b";
  ctx.fillRect(0, 0, w, h);
  ctx.fillStyle = "#171c26";
  ctx.fillRect(0, 0, w, RULER_H);
  const step = TICK_STEPS.find((st) => st * pxPerSec >= MIN_TICK_PX) ?? 3600;
  ctx.font = `${(11 * u).toFixed(2)}px sans-serif`;
  for (let t = Math.ceil(viewStart / step) * step; t <= viewEnd; t += step) {
    const x = timeToXFixed(t);
    ctx.strokeStyle = "#242c3b";
    ctx.beginPath();
    ctx.moveTo(x, RULER_H);
    ctx.lineTo(x, h);
    ctx.stroke();
    ctx.fillStyle = "#8b98ad";
    ctx.fillText(fmtShort(t), x + 4, 16);
  }
  const edgeBottom = lay.clipTop;
  if (inPoint !== null && outPoint !== null && outPoint > inPoint) {
    const x1 = timeToXFixed(inPoint);
    const x2 = timeToXFixed(outPoint);
    ctx.fillStyle = "rgba(56,189,248,0.16)";
    ctx.fillRect(x1, RULER_H, x2 - x1, h - RULER_H);
  }
  const drawEdge = (t: number | null, color: string, label: string) => {
    if (t === null) return;
    const x = timeToXFixed(t);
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
  const primaryBase = laneBottom(lay, 0);
  if (showDynamic) drawTrack(heat.dyn, heat.peakDyn, colors.dyn, DYN_FLOOR, primaryBase, lay.laneH);
  if (showMic) drawTrack(heat.mic, heat.peakMic, colors.mic, 0, primaryBase, lay.laneH);
  if (showApm) drawTrack(heat.apm, heat.peakApm, colors.apm, 0, primaryBase, lay.laneH);
  const laneTracks = tracks.slice(1);
  laneTracks.forEach((track, i) => {
    const lane = laneHeat[i];
    const color = track.muted ? "#64748b" : track.kind === "video" ? colors.dyn : colors.mic;
    if (lane) drawTrack(lane.values, lane.peak, color, 0, laneBottom(lay, i + 1), lay.laneH);
    ctx.fillStyle = track.muted ? "rgba(100,116,139,0.9)" : "rgba(148,163,184,0.9)";
    ctx.font = `${(11 * u).toFixed(2)}px sans-serif`;
    ctx.fillText(track.name, 4 * u, laneTop(lay, i + 1) + 13 * u);
  });
  const drawItemSpans = (track: Track, laneIdx: number) => {
    const top = laneTop(lay, laneIdx);
    const bottom = laneBottom(lay, laneIdx);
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
        const label = item.kind === "text" ? item.text : (item.source.split("/").pop() ?? "");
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
      const x1 = timeToXFixed(seg.start);
      const x2 = timeToXFixed(seg.end);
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
  if (showClips)
    for (const clip of clips) {
      const shift = drag && drag.mode === "clip" && drag.id === clip.id ? drag.delta : 0;
      const x1 = timeToXFixed(clip.in + shift);
      const x2 = timeToXFixed(clip.out + shift);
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
  if (showHighlights)
    for (const [i, hl] of highlights.entries()) {
      if (!Number.isFinite(hl.start) || !Number.isFinite(hl.end)) continue;
      const shift = drag && drag.mode === "hl" && drag.index === i ? drag.delta : 0;
      const hx1 = timeToXFixed(hl.start + shift);
      const hx2 = timeToXFixed(hl.end + shift);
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
      const t = drag && drag.mode === "marker" && drag.id === marker.id ? drag.t : marker.t;
      const x = timeToXFixed(t);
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
  const px = timeToXFixed(currentTime);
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
}
