// Таймлайн: canvas с линейкой, маркерами-флагами, диапазонами клипов и плейхедом.
// Прокрутка — колесо; зум — Ctrl+колесо к курсору; пан — drag с Shift/средней
// кнопкой; клик — перемотка; drag маркера — правка таймкода (commit по отпусканию).
// Внизу — скроллбар видимого окна (drag бегунка/клик по треку); при
// воспроизведении вид следует за плейхедом — тот не уходит за окно зума.
import { useEffect, useRef } from "react";
import type { ApmSample, Clip, FlagDef, Marker } from "./types";
import { fmtShort } from "./time";

interface Props {
  height: number;
  duration: number;
  currentTime: number;
  viewStart: number;
  pxPerSec: number;
  markers: Marker[];
  clips: Clip[];
  /** Сэмплы APM (тепловая карта), отсортированы по `t`. */
  apm: ApmSample[];
  /** Показывать маркеры-флаги (тоггл отображения, данные не меняются). */
  showFlags: boolean;
  /** Показывать тепловую карту APM. */
  showApm: boolean;
  inPoint: number | null;
  outPoint: number | null;
  flags: Map<string, FlagDef>;
  selectedMarkerId: string | null;
  onViewChange: (viewStart: number, pxPerSec: number) => void;
  onSeek: (t: number) => void;
  onMarkerMove: (id: string, t: number) => void;
  onSelectMarker: (id: string | null) => void;
}

const RULER_H = 26;
const CLIP_BAND = 32;
const MIN_TICK_PX = 80;
const TICK_STEPS = [0.1, 0.2, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1800, 3600];
// Тепловая карта APM: столбцы растут от нижнего края таймлайна; самый высокий
// пик достигает центра высоты таймлайна, остальное скейлится относительно него
// (и высота, и яркость). Нет действий — столбца нет.
const APM_COL_PX = 4;
const APM_COLOR = "56, 189, 248";

type Drag =
  | { mode: "pan"; startX: number; startView: number }
  | { mode: "marker"; id: string; t: number }
  | { mode: "scrub" }
  | null;

export default function Timeline(props: Props) {
  const wrapRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const dragRef = useRef<Drag>(null);
  const thumbRef = useRef<HTMLDivElement>(null);
  const trackRef = useRef<HTMLDivElement>(null);
  const barDragRef = useRef<{ startX: number; startView: number; barW: number } | null>(null);
  const propsRef = useRef(props);
  propsRef.current = props;
  const drawRef = useRef<() => void>(() => {});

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
    const { currentTime, viewStart, pxPerSec, markers, clips, flags, selectedMarkerId } =
      propsRef.current;
    const { inPoint, outPoint, duration, apm, showFlags, showApm } = propsRef.current;

    const dpr = window.devicePixelRatio || 1;
    const w = wrap.clientWidth;
    const h = wrap.clientHeight;
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);

    const timeToX = (t: number) => (t - viewStart) * pxPerSec;
    const viewEnd = viewStart + w / pxPerSec;

    // фон + линейка
    ctx.fillStyle = "#10141b";
    ctx.fillRect(0, 0, w, h);
    ctx.fillStyle = "#171c26";
    ctx.fillRect(0, 0, w, RULER_H);

    // сетка времени
    const step = TICK_STEPS.find((s) => s * pxPerSec >= MIN_TICK_PX) ?? 3600;
    ctx.font = "11px sans-serif";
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

    // диапазон In → Out (будущий клип)
    const edgeBottom = h - CLIP_BAND - 2;
    if (inPoint !== null && outPoint !== null && outPoint > inPoint) {
      const x1 = timeToX(inPoint);
      const x2 = timeToX(outPoint);
      ctx.fillStyle = "rgba(56,189,248,0.16)";
      ctx.fillRect(x1, RULER_H, x2 - x1, edgeBottom - RULER_H);
    }
    const drawEdge = (t: number | null, color: string, label: string) => {
      if (t === null) return;
      const x = timeToX(t);
      if (x < -2 || x > w + 2) return;
      ctx.strokeStyle = color;
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.moveTo(x, RULER_H);
      ctx.lineTo(x, edgeBottom);
      ctx.stroke();
      ctx.lineWidth = 1;
      ctx.fillStyle = color;
      ctx.font = "bold 10px sans-serif";
      ctx.fillText(label, x + 3, RULER_H + 11);
    };
    drawEdge(inPoint, "#38bdf8", "IN");
    drawEdge(outPoint, "#fbbf24", "OUT");

    // диапазоны клипов
    const clipTop = h - CLIP_BAND - 2;
    for (const clip of clips) {
      const x1 = timeToX(clip.in);
      const x2 = timeToX(clip.out);
      if (x2 < 0 || x1 > w) continue;
      ctx.fillStyle = clip.enabled ? "rgba(34,197,94,0.20)" : "rgba(120,130,145,0.14)";
      ctx.fillRect(x1, clipTop, Math.max(2, x2 - x1), CLIP_BAND);
      ctx.strokeStyle = clip.enabled ? "#22c55e" : "#64748b";
      ctx.strokeRect(x1, clipTop, Math.max(2, x2 - x1), CLIP_BAND);
      if (x2 - x1 > 60) {
        ctx.fillStyle = "#a7f3d0";
        ctx.fillText(clip.name, x1 + 4, clipTop + 14);
      }
    }

    // APM: тепловая карта — столбцы от нижнего края таймлайна; пик = центр
    // высоты, остальное скейлится относительно пика
    const drawApm = () => {
      if (!showApm || apm.length === 0) return;
      // Сэмплы хранят действия за секунду [t, t+1); для столбца считаем
      // среднее число действий в секунду на его интервале.
      const values: number[] = [];
      let idx = 0;
      for (let x = 0; x < w; x += APM_COL_PX) {
        const ta = viewStart + x / pxPerSec;
        const tb = viewStart + (x + APM_COL_PX) / pxPerSec;
        while (idx < apm.length && apm[idx].t + 1 <= ta) idx++;
        let weighted = 0; // действия × перекрытие с интервалом столбца
        for (let j = idx; j < apm.length && apm[j].t < tb; j++) {
          const overlap = Math.min(tb, apm[j].t + 1) - Math.max(ta, apm[j].t);
          if (overlap > 0) weighted += apm[j].n * overlap;
        }
        values.push(weighted / (tb - ta));
      }
      // Пик видимого участка = центр высоты таймлайна.
      let peak = 0;
      for (const v of values) peak = Math.max(peak, v);
      if (peak <= 0) return;
      const peakH = h / 2;
      for (let i = 0; i < values.length; i++) {
        const level = values[i] / peak;
        if (level <= 0) continue;
        const barH = Math.max(2, level * peakH);
        ctx.fillStyle = `rgba(${APM_COLOR}, ${(0.2 + 0.75 * level).toFixed(3)})`;
        ctx.fillRect(i * APM_COL_PX, h - barH, APM_COL_PX - 1, barH);
      }
    };
    drawApm();

    // маркеры
    ctx.font = "15px sans-serif";
    if (showFlags) {
      for (const marker of markers) {
        const drag = dragRef.current;
        const t =
          drag && drag.mode === "marker" && drag.id === marker.id ? drag.t : marker.t;
        const x = timeToX(t);
        if (x < -20 || x > w + 20) continue;
        const selected = marker.id === selectedMarkerId;
        ctx.strokeStyle = selected ? "#f59e0b" : "#ef4444";
        ctx.lineWidth = selected ? 2 : 1;
        ctx.beginPath();
        ctx.moveTo(x, RULER_H);
        ctx.lineTo(x, clipTop);
        ctx.stroke();
        ctx.lineWidth = 1;
        const flag = flags.get(marker.flag);
        ctx.fillStyle = selected ? "#fde68a" : "#fca5a5";
        ctx.fillText(flag?.emoji ?? "❓", x - 7, RULER_H + 16);
      }
    }

    // плейхед
    const px = timeToX(currentTime);
    if (px >= 0 && px <= w) {
      ctx.strokeStyle = "#f8fafc";
      ctx.beginPath();
      ctx.moveTo(px, 0);
      ctx.lineTo(px, h);
      ctx.stroke();
      ctx.fillStyle = "#f8fafc";
      ctx.beginPath();
      ctx.moveTo(px - 5, 0);
      ctx.lineTo(px + 5, 0);
      ctx.lineTo(px, 9);
      ctx.closePath();
      ctx.fill();
    }

    // бегунок скроллбара — зеркало видимого окна на общей длине записи
    const thumb = thumbRef.current;
    const track = trackRef.current;
    if (thumb && track && duration > 0) {
      const trackW = track.clientWidth;
      const viewLen = w / pxPerSec;
      const thumbW = Math.min(trackW, Math.max(24, (viewLen / duration) * trackW));
      const left = Math.min(trackW - thumbW, (viewStart / duration) * trackW);
      thumb.style.width = `${thumbW}px`;
      thumb.style.transform = `translateX(${Math.max(0, left)}px)`;
    }
  };
  drawRef.current = draw;

  // перерисовка на каждый рендер
  useEffect(() => {
    draw();
  });

  // Плейхед не теряется за краем видимого окна: при выходе (воспроизведение,
  // перемотка) окно следует за ним — плейхед на четверти окна.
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
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [props.currentTime]);

  // перерисовка при ресайзе
  useEffect(() => {
    const wrap = wrapRef.current;
    if (!wrap) return;
    const observer = new ResizeObserver(() => drawRef.current());
    observer.observe(wrap);
    return () => observer.disconnect();
  }, []);

  // колесо — прокрутка таймлайна, Ctrl+колесо — зум; с preventDefault, поэтому
  // нативный слушатель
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
        // зум к курсору
        const cursorT = p.viewStart + x / p.pxPerSec;
        const factor = e.deltaY < 0 ? 1.25 : 0.8;
        const minPps = width / Math.max(1, p.duration);
        const pps = Math.min(Math.max(minPps, p.pxPerSec * factor), 500);
        const vs = clampView(cursorT - x / pps, pps, width);
        p.onViewChange(vs, pps);
        return;
      }
      // прокрутка: колесо/трекпад двигают видимое окно по времени
      const delta = (e.deltaX !== 0 ? e.deltaX : e.deltaY) * (e.deltaMode === 1 ? 40 : 1);
      p.onViewChange(
        clampView(p.viewStart + delta / p.pxPerSec, p.pxPerSec, width),
        p.pxPerSec,
      );
    };
    canvas.addEventListener("wheel", onWheel, { passive: false });
    return () => canvas.removeEventListener("wheel", onWheel);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const hitMarker = (x: number): Marker | null => {
    const { markers, viewStart, pxPerSec, showFlags } = propsRef.current;
    if (!showFlags) return null; // флаги скрыты — перетаскивать их нельзя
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

  const mouseX = (e: React.MouseEvent): number => {
    const rect = canvasRef.current!.getBoundingClientRect();
    return e.clientX - rect.left;
  };

  const onMouseDown = (e: React.MouseEvent) => {
    const p = propsRef.current;
    const x = mouseX(e);
    const t = Math.min(Math.max(0, p.viewStart + x / p.pxPerSec), p.duration);
    const marker = hitMarker(x);
    if (marker && !e.shiftKey && e.button === 0) {
      dragRef.current = { mode: "marker", id: marker.id, t: marker.t };
      p.onSelectMarker(marker.id);
      draw();
      return;
    }
    if (e.shiftKey || e.button === 1) {
      dragRef.current = { mode: "pan", startX: e.clientX, startView: p.viewStart };
      return;
    }
    dragRef.current = { mode: "scrub" };
    p.onSeek(t);
  };

  const onMouseMove = (e: React.MouseEvent) => {
    const drag = dragRef.current;
    if (!drag) return;
    const p = propsRef.current;
    const x = mouseX(e);
    if (drag.mode === "marker") {
      drag.t = Math.min(Math.max(0, p.viewStart + x / p.pxPerSec), p.duration);
      draw();
    } else if (drag.mode === "pan") {
      const delta = e.clientX - drag.startX;
      p.onViewChange(clampView(drag.startView - delta / p.pxPerSec, p.pxPerSec, canvasRef.current!.clientWidth), p.pxPerSec);
    } else {
      p.onSeek(Math.min(Math.max(0, p.viewStart + x / p.pxPerSec), p.duration));
    }
  };

  const onMouseUp = () => {
    const drag = dragRef.current;
    dragRef.current = null;
    if (drag && drag.mode === "marker") {
      propsRef.current.onMarkerMove(drag.id, drag.t);
    }
    draw();
  };

  // скроллбар: drag бегунка — панорама, клик по треку — прыжок к позиции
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

  return (
    <>
      <div className="timeline-wrap" ref={wrapRef} style={{ height: props.height }}>
        <canvas
          ref={canvasRef}
          onMouseDown={onMouseDown}
          onMouseMove={onMouseMove}
          onMouseUp={onMouseUp}
          onMouseLeave={onMouseUp}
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
