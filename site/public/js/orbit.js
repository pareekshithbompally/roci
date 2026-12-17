import { TAU, approach, clamp } from './math.js';

/* What Roci pulls out of meetings. `links` index into this list. */
const NAMES = [
  { name: 'Priya', radius: 265, height: -190, angle: 0.2, links: [1, 6] },
  { name: 'Atlas launch', radius: 330, height: -60, angle: 1.5, links: [4] },
  { name: 'Budget review', radius: 300, height: 70, angle: 2.9, links: [3, 5] },
  { name: 'Marcus', radius: 235, height: -250, angle: 3.9, links: [4] },
  { name: 'Thursday’s stand-up', radius: 350, height: -120, angle: 4.6, links: [] },
  { name: 'Pricing page', radius: 290, height: 20, angle: 5.5, links: [6] },
  { name: 'Lena', radius: 250, height: 130, angle: 0.9, links: [] },
];
const TURN_SPEED = 0.11;
const TRAIL = 0.16;
const MIN_WIDTH = 620;
const POINTER_REACH = 46;
const HULL_TOP = -292;
const HULL_HEIGHT = 450;
const HULL_HALF_WIDTH = 190;

const bone = (alpha) => `rgba(255,238,221,${alpha})`;

/** People and projects circling the ship, each tied to it and to one another. */
export class Orbit {
  constructor(hullNodes) {
    const anchor = () => hullNodes[Math.floor(Math.random() * hullNodes.length)];
    this.bodies = NAMES.map((body) => ({ ...body, anchors: [anchor(), anchor()], focus: 0 }));
  }

  update(age, clock, dt, camera, flight, pointer) {
    this.alpha = camera.width < MIN_WIDTH ? 0 : clamp(age - 2.6);
    this.camera = camera;
    const climb = flight.climb(TRAIL);
    for (const body of this.bodies) {
      const angle = body.angle + clock * TURN_SPEED;
      const spot = camera.project(Math.cos(angle) * body.radius, body.height, Math.sin(angle) * body.radius, climb);
      const isNear = Math.hypot(pointer.x - spot.x, pointer.y - spot.y) < POINTER_REACH;
      Object.assign(body, spot, {
        isFront: spot.depth > 0,
        isLeft: spot.x < camera.centerX,
        nearness: clamp((spot.depth + 350) / 700),
        focus: approach(body.focus, isNear ? 1 : 0, 9, dt),
      });
    }
  }

  drawBack(ctx) {
    if (!this.alpha) return;
    ctx.strokeStyle = bone(0.2 * this.alpha);
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (const body of this.bodies) {
      for (const link of body.links) {
        ctx.moveTo(body.x, body.y);
        ctx.lineTo(this.bodies[link].x, this.bodies[link].y);
      }
    }
    ctx.stroke();
    this.drawBodies(ctx, false);
  }

  drawFront(ctx) {
    if (this.alpha) this.drawBodies(ctx, true);
  }

  drawBodies(ctx, isFront) {
    for (const body of this.bodies) if (body.isFront === isFront) this.drawBody(ctx, body);
  }

  drawBody(ctx, body) {
    const { x, y, nearness, focus } = body;
    const alpha = this.alpha * (0.3 + 0.7 * nearness);
    ctx.strokeStyle = bone(alpha * (0.3 + 0.6 * focus));
    ctx.lineWidth = 1 + focus;
    ctx.beginPath();
    for (const { sx, sy } of body.anchors) {
      ctx.moveTo(x, y);
      ctx.lineTo(sx, sy);
    }
    ctx.stroke();
    ctx.fillStyle = bone(alpha);
    ctx.beginPath();
    ctx.arc(x, y, 2.5 + 2.5 * nearness + 2 * focus, 0, TAU);
    ctx.fill();
    this.drawName(ctx, body, alpha * this.legibility(body));
  }

  drawName(ctx, { name, x, y, isLeft, nearness, focus }, alpha) {
    if (alpha < 0.01) return;
    ctx.fillStyle = bone(alpha);
    ctx.font = `${focus > 0.5 ? 650 : 500} ${13 + 3 * nearness}px system-ui`;
    ctx.textAlign = isLeft ? 'right' : 'left';
    ctx.textBaseline = 'middle';
    ctx.fillText(name, x + (isLeft ? -12 : 12), y);
  }

  /** Names fade out over the hull and behind a nearer name, so none is ever half covered. */
  legibility(body) {
    const fromHull = Math.abs(body.x - this.camera.centerX) / this.camera.scale;
    const hullWidth = clamp((body.height - HULL_TOP) / HULL_HEIGHT) * HULL_HALF_WIDTH;
    let clear = clamp((fromHull - hullWidth) / 40);
    for (const other of this.bodies) {
      const covers = other.depth > body.depth && other.isLeft === body.isLeft && Math.abs(other.x - body.x) < 150;
      if (covers) clear = Math.min(clear, clamp((Math.abs(other.y - body.y) - 14) / 10));
    }
    return clear;
  }
}
