import { TAU, clamp, easeOut, lerp } from './math.js';
import { buildShip } from './mesh.js';

const BONE = '#fff1e0';
const RUST = '#8f3917';
const LIGHT_SIDE = { dim: [236, 160, 108], lit: [255, 240, 222], glow: [255, 252, 246], edge: 'rgba(150,62,28,.5)' };
const DARK_SIDE = { dim: [82, 26, 10], lit: [158, 66, 32], glow: [240, 140, 80], edge: 'rgba(255,205,165,.5)' };
const VOICE_WIDTH = 1100;
const ASSEMBLED_AT = 3;
const SIGNAL_EVERY = 0.42;
const SIGNAL_HOPS = 9;
const POINTER_REACH = 34;

const mix = (from, to, t) => from.map((channel, i) => lerp(channel, to[i], t));
const pick = (items) => items[Math.floor(Math.random() * items.length)];

/** The ship. It begins as a voice along the horizon, climbs into shape, then signals run through it. */
export class Hull {
  constructor() {
    Object.assign(this, buildShip());
    const seats = this.nodes.map((_, i) => (i + 0.5) / this.nodes.length - 0.5).sort(() => Math.random() - 0.5);
    this.nodes.forEach((node, i) => {
      node.seat = seats[i];
      node.delay = Math.random() * 0.5 + ((160 - node.y) / 450) * 0.75;
      node.isHub = node.links.size > 7;
    });
    this.reset();
  }

  reset() {
    this.signals = [];
    this.nextSignal = SIGNAL_EVERY;
    for (const node of this.nodes) node.heat = 0;
  }

  update(age, dt, camera, flight, pointer) {
    const climb = flight.climb();
    const voice = clamp(age / 0.35) * (1 - clamp((age - 1.25) / 0.6));
    for (const node of this.nodes) {
      const home = camera.project(node.x, node.y, node.z, climb);
      node.placed = easeOut((age - 1 - node.delay) / 1.25);
      node.heat = Math.max(0, node.heat - dt * 1.5);
      if (node.placed === 1) Object.assign(node, { sx: home.x, sy: home.y });
      else this.rise(node, home, age, voice, camera);
    }
    if (age > ASSEMBLED_AT) this.think(dt, pointer);
  }

  rise(node, home, age, voice, camera) {
    const u = node.seat * 2;
    const wave = Math.sin(u * 19 + age * 11) * Math.sin(u * 7 - age * 4.3) * Math.exp(-u * u * 3.2);
    const swing = Math.sin(node.placed * Math.PI) * 60 * camera.scale * Math.sign(node.seat);
    node.footX = camera.centerX + node.seat * Math.min(camera.width * 0.86, VOICE_WIDTH);
    node.footY = camera.horizonAt(node.footX) - 3;
    const top = node.footY - 1 - Math.abs(wave) * (0.75 + 0.25 * Math.sin(u * 90)) * 150 * voice;
    node.sx = lerp(node.footX, home.x, node.placed) + swing;
    node.sy = lerp(top, home.y, node.placed);
  }

  /** Signals hop from node to node, and the pointer wakes the nodes near it. */
  think(dt, pointer) {
    this.nextSignal -= dt;
    if (this.nextSignal < 0) {
      this.nextSignal = SIGNAL_EVERY;
      this.hop({ to: pick(this.nodes), hops: SIGNAL_HOPS });
    }
    const moving = this.signals;
    this.signals = [];
    for (const signal of moving) {
      signal.progress += dt * 6;
      if (signal.progress < 1) this.signals.push(signal);
      else this.hop(signal);
    }
    for (const node of this.nodes) {
      if (Math.hypot(node.sx - pointer.x, node.sy - pointer.y) < POINTER_REACH) node.heat = Math.max(node.heat, 0.8);
    }
  }

  hop({ to, hops }) {
    to.heat = 1;
    if (hops > 0) this.signals.push({ from: to, to: pick([...to.links]), progress: 0, hops: hops - 1 });
  }

  draw(ctx, age, yaw) {
    this.drawVoice(ctx);
    for (const facet of this.facets) this.drawFacet(ctx, facet, age, yaw);
    this.drawEdges(ctx, true);
    this.drawEdges(ctx, false);
    this.drawNodes(ctx);
    this.drawSignals(ctx);
  }

  drawVoice(ctx) {
    ctx.strokeStyle = BONE;
    ctx.lineWidth = 2.6;
    ctx.lineCap = 'round';
    ctx.beginPath();
    for (const node of this.nodes) {
      if (node.placed > 0) continue;
      ctx.moveTo(node.sx, node.sy);
      ctx.lineTo(node.footX, node.footY);
    }
    ctx.stroke();
  }

  drawFacet(ctx, { nodes: [a, b, c], isLight, tone, phase }, age, yaw) {
    const alpha = (Math.min(a.placed, b.placed, c.placed) - 0.75) * 4;
    if (alpha <= 0) return;
    const side = isLight ? LIGHT_SIDE : DARK_SIDE;
    const light = 0.5 + yaw * 0.55 + (tone - 0.5) * 0.5 + Math.sin(age / 1.5 + phase) * 0.1;
    const base = mix(side.dim, side.lit, clamp(light));
    const [red, green, blue] = mix(base, side.glow, (a.heat + b.heat + c.heat) / 3);
    ctx.fillStyle = `rgba(${red | 0},${green | 0},${blue | 0},${alpha * 0.93})`;
    ctx.beginPath();
    ctx.moveTo(a.sx, a.sy);
    ctx.lineTo(b.sx, b.sy);
    ctx.lineTo(c.sx, c.sy);
    ctx.fill();
  }

  drawEdges(ctx, isLight) {
    ctx.strokeStyle = (isLight ? LIGHT_SIDE : DARK_SIDE).edge;
    ctx.lineWidth = 0.9;
    ctx.beginPath();
    for (const { from, to, isLight: edgeIsLight } of this.edges) {
      if (edgeIsLight !== isLight || Math.min(from.placed, to.placed) < 0.55) continue;
      ctx.moveTo(from.sx, from.sy);
      ctx.lineTo(to.sx, to.sy);
    }
    ctx.stroke();
  }

  drawNodes(ctx) {
    for (const node of this.nodes) {
      const onLightSide = node.placed > 0.9 && node.x < -1;
      ctx.fillStyle = onLightSide && node.heat < 0.3 ? RUST : BONE;
      ctx.beginPath();
      ctx.arc(node.sx, node.sy, (node.isHub ? 3 : 1.8) + node.heat * 3, 0, TAU);
      ctx.fill();
    }
  }

  drawSignals(ctx) {
    ctx.strokeStyle = '#fffaf0';
    ctx.lineWidth = 2.4;
    ctx.beginPath();
    for (const { from, to, progress } of this.signals) {
      ctx.moveTo(from.sx, from.sy);
      ctx.lineTo(lerp(from.sx, to.sx, progress), lerp(from.sy, to.sy, progress));
    }
    ctx.stroke();
  }
}
