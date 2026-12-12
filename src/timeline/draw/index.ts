import { timelineLayout } from "../geometry";
import { T } from "../theme";
import {
  drawBands,
  drawFlags,
  drawHeat,
  drawItems,
  drawLanes,
  drawPlayhead,
  drawRuler,
  drawSelection,
  type Scene,
} from "./layers";

export type DrawScene = Scene;

export function drawTimeline(ctx: CanvasRenderingContext2D, s: DrawScene) {
  const lay = timelineLayout(s.h, s.u, s.tracks.length);
  ctx.fillStyle = T.bg;
  ctx.fillRect(0, 0, s.w, s.h);
  drawLanes(ctx, lay, s);
  drawRuler(ctx, lay, s);
  drawSelection(ctx, lay, s);
  drawHeat(ctx, lay, s);
  drawBands(ctx, lay, s);
  drawItems(ctx, lay, s);
  drawFlags(ctx, lay, s);
  drawPlayhead(ctx, lay, s);
}
