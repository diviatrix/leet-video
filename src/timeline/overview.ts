export interface OverviewScene {
  w: number;
  h: number;
  u: number;
  duration: number;
  viewStart: number;
  viewLen: number;
  highlights: { start: number; end: number }[];
  clips: { in: number; out: number }[];
  markers: { t: number }[];
  inPoint: number | null;
  outPoint: number | null;
}

export function drawOverview(ctx: CanvasRenderingContext2D, s: OverviewScene) {
  const { w, h, u, duration, viewStart, viewLen, highlights, clips, markers, inPoint, outPoint } =
    s;
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#171c26";
  ctx.fillRect(0, 0, w, h);
  if (!(duration > 0) || w <= 0) return;
  const x = (t: number) => (Math.min(Math.max(t, 0), duration) / duration) * w;
  if (inPoint !== null && outPoint !== null && outPoint > inPoint) {
    ctx.fillStyle = "rgba(56,189,248,0.20)";
    ctx.fillRect(x(inPoint), 0, Math.max(u, x(outPoint) - x(inPoint)), h);
  }
  const barTop = h * 0.25;
  const barH = Math.max(u, h * 0.5);
  ctx.fillStyle = "rgba(34,197,94,0.55)";
  for (const c of clips) {
    ctx.fillRect(x(c.in), barTop, Math.max(u, x(c.out) - x(c.in)), barH);
  }
  ctx.fillStyle = "rgba(251,191,36,0.85)";
  for (const hl of highlights) {
    if (!Number.isFinite(hl.start) || !Number.isFinite(hl.end)) continue;
    ctx.fillRect(x(hl.start), 0, Math.max(u, x(hl.end) - x(hl.start)), h);
  }
  ctx.fillStyle = "rgba(252,165,165,0.9)";
  for (const m of markers) {
    if (!Number.isFinite(m.t)) continue;
    ctx.fillRect(x(m.t) - u / 2, 0, Math.max(u, u), h);
  }
  const vx1 = x(viewStart);
  const vx2 = x(viewStart + viewLen);
  ctx.strokeStyle = "#e2e8f0";
  ctx.lineWidth = Math.max(u, u);
  ctx.strokeRect(vx1, 0, Math.max(2 * u, vx2 - vx1), h);
}

export const overviewTimeToT = (px: number, w: number, duration: number): number =>
  w > 0 ? Math.min(Math.max((px / w) * duration, 0), duration) : 0;
