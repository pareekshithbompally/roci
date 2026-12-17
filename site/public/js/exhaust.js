import { clamp } from './math.js';

const TAIL = 66;
const PUFFS_PER_SECOND = 540;
const PUFF_SIZE = 128;

const spread = (width) => (Math.random() - 0.5) * width;

/** One soft puff, painted once and stamped for every particle. */
function paintPuff() {
  const puff = document.createElement('canvas');
  puff.width = puff.height = PUFF_SIZE;
  const ctx = puff.getContext('2d');
  const middle = PUFF_SIZE / 2;
  const fade = ctx.createRadialGradient(middle, middle, 0, middle, middle, middle);
  fade.addColorStop(0, 'rgba(255,240,222,.9)');
  fade.addColorStop(0.5, 'rgba(255,232,206,.45)');
  fade.addColorStop(1, 'rgba(255,224,190,0)');
  ctx.fillStyle = fade;
  ctx.fillRect(0, 0, PUFF_SIZE, PUFF_SIZE);
  return puff;
}

/** The flame under the ship, and the smoke that rolls out over the planet. */
export class Exhaust {
  puff = paintPuff();
  particles = [];
  owed = 0;

  update(age, clock, dt, camera, flight) {
    this.nozzle = camera.project(0, TAIL, 0, flight.climb());
    this.thrust = flight.thrust;
    this.lit = clamp((age - 2.1) / 0.9) * camera.scale;
    this.flicker = Math.sin(clock * 14) * 5;
    if (flight.isBurning) this.emit(dt, camera);
    for (const particle of this.particles) this.drift(particle, dt, camera);
    this.particles = this.particles.filter((particle) => particle.life > 0);
  }

  emit(dt, { scale, horizon }) {
    this.owed += dt * PUFFS_PER_SECOND;
    for (; this.owed >= 1; this.owed--) {
      this.particles.push({
        x: this.nozzle.x + spread(26 * scale),
        y: Math.min(this.nozzle.y + 40 * scale, horizon),
        vx: spread(60),
        vy: 260 + Math.random() * 420,
        radius: (6 + Math.random() * 19) * scale,
        life: 1,
      });
    }
  }

  drift(particle, dt, camera) {
    particle.x += particle.vx * dt;
    particle.y += particle.vy * dt;
    particle.life -= dt * (particle.vy ? 0.75 : 0.5);
    const ground = camera.horizonAt(particle.x) - particle.radius * 0.3;
    if (particle.y < ground) return;
    if (particle.vy) particle.vx = Math.sign(particle.vx) * (90 + Math.random() * 420);
    particle.vy = 0;
    particle.y = ground;
    particle.vx *= Math.exp(-1.5 * dt);
    particle.radius += dt * 70 * camera.scale;
  }

  draw(ctx) {
    if (this.lit > 0) this.drawFlame(ctx);
    for (const { x, y, radius, life } of this.particles) {
      ctx.globalAlpha = life * 0.6;
      ctx.drawImage(this.puff, x - radius, y - radius, radius * 2, radius * 2);
    }
    ctx.globalAlpha = 1;
  }

  drawFlame(ctx) {
    const { x, y } = this.nozzle;
    const length = (70 + this.flicker + this.thrust * 210) * this.lit;
    const width = (17 + this.thrust * 13) * this.lit;
    const fade = ctx.createLinearGradient(0, y, 0, y + length);
    fade.addColorStop(0, `rgba(255,246,232,${0.75 + 0.25 * this.thrust})`);
    fade.addColorStop(1, 'rgba(255,214,160,0)');
    ctx.fillStyle = fade;
    ctx.beginPath();
    ctx.arc(x, y + width, width, Math.PI, 0);
    ctx.quadraticCurveTo(x + width * 0.8, y + length * 0.6, x, y + length);
    ctx.quadraticCurveTo(x - width * 0.8, y + length * 0.6, x - width, y + width);
    ctx.fill();
  }
}
