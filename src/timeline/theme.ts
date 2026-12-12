export const T = {
  bg: "#0f131b",
  rulerBg: "#161b25",
  laneA: "#131823",
  laneB: "#161c28",
  grid: "#242c3b",
  text: "#e2e8f0",
  dim: "#8b98ad",
  playhead: "#f8fafc",
  selFill: "rgba(56,189,248,0.14)",
  selIn: "#38bdf8",
  selOut: "#fbbf24",
  clipFill: "rgba(52,211,153,0.32)",
  clipBorder: "#34d399",
  clipOffFill: "rgba(100,116,139,0.22)",
  clipOffBorder: "#64748b",
  hlFill: "rgba(251,191,36,0.32)",
  hlBorder: "#fbbf24",
  subFill: "rgba(148,163,184,0.22)",
  subBorder: "rgba(203,213,225,0.55)",
  item: {
    video: ["rgba(59,130,246,0.45)", "#60a5fa"],
    audio: ["rgba(34,197,94,0.42)", "#4ade80"],
    overlay: ["rgba(249,115,22,0.42)", "#fb923c"],
    sound: ["rgba(20,184,166,0.42)", "#2dd4bf"],
    text: ["rgba(168,85,247,0.42)", "#c084fc"],
  } as Record<string, [string, string]>,
  selected: "#38bdf8",
};

export const roundRect = (
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
) => {
  const rr = Math.max(0, Math.min(r, w / 2, h / 2));
  ctx.beginPath();
  ctx.moveTo(x + rr, y);
  ctx.arcTo(x + w, y, x + w, y + h, rr);
  ctx.arcTo(x + w, y + h, x, y + h, rr);
  ctx.arcTo(x, y + h, x, y, rr);
  ctx.arcTo(x, y, x + w, y, rr);
  ctx.closePath();
};
