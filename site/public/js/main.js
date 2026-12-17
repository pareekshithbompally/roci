import { Camera } from './camera.js';
import { Exhaust } from './exhaust.js';
import { Flight } from './flight.js';
import { Hull } from './hull.js';
import { Orbit } from './orbit.js';
import { drawPlanet } from './planet.js';

const MAX_PIXEL_RATIO = 2;
const MAX_STEP = 0.05;
const SHAKE = 5;
const FINISHED_AGE = 9;

const main = document.querySelector('main');
const button = document.querySelector('.get');
const sky = document.querySelector('#sky').getContext('2d');
const planet = document.querySelector('#planet').getContext('2d');
const isStill = matchMedia('(prefers-reduced-motion: reduce)').matches;

const camera = new Camera();
const flight = new Flight();
const hull = new Hull();
const orbit = new Orbit(hull.nodes);
const exhaust = new Exhaust();
const pointer = { x: innerWidth / 2, y: innerHeight / 2 };

let clock = 0;
let age = isStill ? FINISHED_AGE : 0;
let previous = performance.now();

function fit(ctx) {
  const ratio = Math.min(devicePixelRatio, MAX_PIXEL_RATIO);
  ctx.canvas.width = innerWidth * ratio;
  ctx.canvas.height = innerHeight * ratio;
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
}

function resize() {
  fit(sky);
  fit(planet);
  camera.resize(innerWidth, innerHeight, main.getBoundingClientRect().top);
  drawPlanet(planet, camera);
  if (isStill) render(0);
}

function render(dt) {
  if (!isStill) camera.update(clock, dt, pointer, flight);
  hull.update(age, dt, camera, flight, pointer);
  orbit.update(age, clock, dt, camera, flight, pointer);
  exhaust.update(age, clock, dt, camera, flight);

  const shake = () => (Math.random() - 0.5) * SHAKE * flight.shake;
  sky.clearRect(0, 0, camera.width, camera.height);
  sky.save();
  sky.translate(shake(), shake());
  orbit.drawBack(sky);
  exhaust.draw(sky);
  hull.draw(sky, age, camera.yaw);
  orbit.drawFront(sky);
  sky.restore();
}

function tick(now) {
  const dt = Math.min(MAX_STEP, Math.max(0, now - previous) / 1000);
  previous = now;
  clock += dt;
  age += dt;
  if (flight.update(dt)) {
    age = 0;
    hull.reset();
  }
  render(dt);
  requestAnimationFrame(tick);
}

addEventListener('resize', resize);
addEventListener('pointermove', ({ clientX, clientY }) => Object.assign(pointer, { x: clientX, y: clientY }));
button.addEventListener('click', () => {
  document.querySelector('.before').hidden = true;
  document.querySelector('.after').hidden = false;
  if (!isStill) flight.start();
});

resize();
if (!isStill) requestAnimationFrame(tick);
