export const TAU = Math.PI * 2;

export const clamp = (value, min = 0, max = 1) => Math.min(max, Math.max(min, value));

export const lerp = (from, to, t) => from + (to - from) * t;

export const easeOut = (t) => 1 - (1 - clamp(t)) ** 4;

/** Moves `from` toward `to` at `rate` per second, the same at any frame rate. */
export const approach = (from, to, rate, dt) => lerp(from, to, 1 - Math.exp(-rate * dt));

/** A repeatable random source, so the ship has the same facets on every visit. */
export function seededRandom(seed) {
  let state = seed;
  return () => {
    state = (state * 16807) % 2147483647;
    return state / 2147483647;
  };
}
