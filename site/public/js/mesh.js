import { seededRandom } from './math.js';

/* The left half of the ship in the app icon, nose to tail. The right half mirrors it. */
const OUTLINE = [[0, -292], [-12, -272], [-174, 130], [-184, 160], [-150, 149], [-26, 84], [0, 56]];
const EDGE_SPACING = 25;
const INNER_SPACING = 21;
const KEEL_GAP = 11;
const FOLD = 0.62;

const random = seededRandom(11);

function isInside(x, y) {
  const px = -Math.abs(x);
  let inside = false;
  OUTLINE.forEach(([ax, ay], i) => {
    const [bx, by] = OUTLINE.at(i - 1);
    if (ay > y !== by > y && px < ((bx - ax) * (y - ay)) / (by - ay) + ax) inside = !inside;
  });
  return inside;
}

function scatterPoints() {
  const points = [];
  const add = (x, y, gap) => {
    if (points.every((p) => Math.hypot(p.x - x, p.y - y) > gap)) points.push({ x, y });
  };
  for (const side of [1, -1]) {
    for (let i = 1; i < OUTLINE.length; i++) {
      const [ax, ay] = OUTLINE[i - 1];
      const [bx, by] = OUTLINE[i];
      const steps = Math.max(1, Math.round(Math.hypot(bx - ax, by - ay) / EDGE_SPACING));
      for (let k = 0; k <= steps; k++) add(side * (ax + ((bx - ax) * k) / steps), ay + ((by - ay) * k) / steps, 9);
    }
  }
  for (let y = OUTLINE[0][1]; y < OUTLINE.at(-1)[1]; y += EDGE_SPACING) add(0, y, 9);
  for (let i = 0; i < 5000; i++) {
    const x = (random() - 0.5) * 370;
    const y = random() * 450 - 290;
    if (Math.abs(x) > KEEL_GAP && isInside(x, y)) add(x, y, INNER_SPACING);
  }
  return points;
}

function circumcircleHolds([a, b, c], p) {
  const d = 2 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y));
  const [a2, b2, c2] = [a, b, c].map((v) => v.x * v.x + v.y * v.y);
  const x = (a2 * (b.y - c.y) + b2 * (c.y - a.y) + c2 * (a.y - b.y)) / d;
  const y = (a2 * (c.x - b.x) + b2 * (a.x - c.x) + c2 * (b.x - a.x)) / d;
  return Math.hypot(p.x - x, p.y - y) < Math.hypot(a.x - x, a.y - y);
}

/** Bowyer–Watson Delaunay triangulation. Returns triples of indices into `points`. */
function triangulate(points) {
  const count = points.length;
  const jitter = () => random() * 0.01;
  const all = points.map((p) => ({ x: p.x + jitter(), y: p.y + jitter() }));
  all.push({ x: -9000, y: -9000 }, { x: 9000, y: -9000 }, { x: 0, y: 9000 });
  let triangles = [[count, count + 1, count + 2]];
  for (let i = 0; i < count; i++) {
    const broken = new Set(triangles.filter((t) => circumcircleHolds(t.map((v) => all[v]), all[i])));
    const rim = new Map();
    for (const [a, b, c] of broken) {
      for (const [from, to] of [[a, b], [b, c], [c, a]]) {
        const key = `${Math.min(from, to)}-${Math.max(from, to)}`;
        if (!rim.delete(key)) rim.set(key, [from, to, i]);
      }
    }
    triangles = triangles.filter((t) => !broken.has(t)).concat([...rim.values()]);
  }
  return triangles.filter((t) => t.every((v) => v < count));
}

/** The ship as a graph: nodes folded along the keel, the facets between them, and their links. */
export function buildShip() {
  const points = scatterPoints();
  const nodes = points.map(({ x, y }) => ({ x, y, z: -Math.abs(x) * FOLD + (random() - 0.5) * 10, links: new Set() }));
  const facets = [];
  const edges = [];
  for (const corners of triangulate(points)) {
    const x = corners.reduce((sum, i) => sum + points[i].x, 0) / 3;
    const y = corners.reduce((sum, i) => sum + points[i].y, 0) / 3;
    if (!isInside(x, y)) continue;
    const trio = corners.map((i) => nodes[i]);
    facets.push({ nodes: trio, isLight: x < 0, tone: random(), phase: random() * 6 });
    trio.forEach((from, i) => {
      const to = trio[(i + 1) % 3];
      if (from.links.has(to)) return;
      from.links.add(to);
      to.links.add(from);
      edges.push({ from, to, isLight: from.x + to.x <= 0 });
    });
  }
  return { nodes, facets, edges };
}
