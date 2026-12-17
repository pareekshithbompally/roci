import { TAU } from './math.js';

/** Painted once per resize on its own layer: a blur this wide is too slow to redraw every frame. */
export function drawPlanet(ctx, { width, height, centerX, horizon, radius }) {
  const centerY = horizon + radius;
  const shade = ctx.createRadialGradient(centerX, centerY, radius * 0.9, centerX, centerY, radius);
  shade.addColorStop(0, '#230a04');
  shade.addColorStop(1, '#43180a');
  ctx.clearRect(0, 0, width, height);
  ctx.shadowColor = 'rgba(255,226,190,.6)';
  ctx.shadowBlur = 60 * devicePixelRatio;
  ctx.fillStyle = shade;
  ctx.beginPath();
  ctx.arc(centerX, centerY, radius, 0, TAU);
  ctx.fill();
}
