import { approach, clamp } from './math.js';

const FOCAL_LENGTH = 1050;
const SHIP_HEIGHT = 560;
/* Together these stay under 1 radian: past that the fold hides the ship's far half. */
const SWAY = 0.4;
const POINTER_TURN = 0.5;

/** Where things are on screen: the horizon, the ship's scale, and its turn toward the pointer. */
export class Camera {
  yaw = 0.35;
  pitch = 0;
  hover = 0;

  resize(width, height, horizon) {
    Object.assign(this, { width, height, horizon });
    this.radius = Math.max(width * 1.15, 900);
    this.scale = Math.min((horizon - 30) / SHIP_HEIGHT, width / 640);
    this.centerX = width / 2;
    this.centerY = horizon / 2 + 26 * this.scale;
  }

  update(clock, dt, pointer, flight) {
    const { calm } = flight;
    const turnX = clamp((pointer.x / this.width) * 2 - 1, -1, 1);
    const turnY = clamp((pointer.y / this.height) * 2 - 1, -1, 1);
    this.yaw = approach(this.yaw, (Math.sin(clock / 3.4) * SWAY + turnX * POINTER_TURN) * calm, 4, dt);
    this.pitch = approach(this.pitch, turnY * 0.22 * calm, 4, dt);
    this.hover = (Math.sin(clock / 1.3) * 5 * calm + flight.squat) * this.scale;
  }

  /** Projects a point in ship space; `climb` is in screen heights. */
  project(x, y, z, climb) {
    const sideways = x * Math.cos(this.yaw) + z * Math.sin(this.yaw);
    const inward = z * Math.cos(this.yaw) - x * Math.sin(this.yaw);
    const upright = y * Math.cos(this.pitch) - inward * Math.sin(this.pitch);
    const depth = inward * Math.cos(this.pitch) + y * Math.sin(this.pitch);
    const size = (FOCAL_LENGTH / (FOCAL_LENGTH - depth)) * this.scale;
    return {
      x: this.centerX + sideways * size,
      y: this.centerY + (upright + 60) * size + this.hover - climb * this.height,
      depth,
    };
  }

  /** The planet's edge at screen position `x`. */
  horizonAt(x) {
    const across = x - this.centerX;
    return this.horizon + this.radius - Math.sqrt(Math.max(0, this.radius ** 2 - across ** 2));
  }
}
