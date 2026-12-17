import { clamp } from './math.js';

const LIFTOFF = 0.5;
const BURNOUT = 2.2;
const DURATION = 4.1;

/** One launch, from ignition until the next ship is due. `time` is null on the ground. */
export class Flight {
  time = null;

  start() {
    this.time ??= 0;
  }

  /** Advances the launch and returns true on the frame it ends. */
  update(dt) {
    if (this.time === null) return false;
    this.time += dt;
    if (this.time < DURATION) return false;
    this.time = null;
    return true;
  }

  get isBurning() {
    return this.time > 0.1 && this.time < BURNOUT;
  }

  get thrust() {
    return clamp((this.time ?? 0) / 0.45);
  }

  /** 1 while hovering, 0 once the engine has the ship. */
  get calm() {
    return 1 - clamp((this.time ?? 0) * 2);
  }

  get squat() {
    return Math.sin(clamp((this.time ?? 0) / 0.55) * Math.PI);
  }

  get shake() {
    return this.time === null ? 0 : Math.max(0, 1 - Math.abs(this.time - 0.9));
  }

  /** Height climbed, in screen heights. `lag` seconds lets the names trail the ship. */
  climb(lag = 0) {
    return Math.max(0, (this.time ?? 0) - LIFTOFF - lag) ** 2.6 * 0.62;
  }
}
