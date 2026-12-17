import type { Cell, Random } from './sand';
import type { ParticleKind } from './look';

export const MAX_PARTICLES = 120;
export const PUSH_STRENGTH = 1.4;
export const IMPULSE_DECAY = 0.86;

export type Particle = {
	x: number;
	y: number;
	speed: number;
	sway: number;
	phase: number;
	pushX: number;
	pushY: number;
	color: number;
	kind: ParticleKind;
};

type Motion = { fall: number; sway: number };

const MOTIONS: Record<ParticleKind, Motion> = {
	snow: { fall: 0.45, sway: 0.18 },
	leaf: { fall: 0.32, sway: 0.5 },
	petal: { fall: 0.26, sway: 0.4 },
	confetti: { fall: 0.6, sway: 0.25 },
	heart: { fall: 0.2, sway: 0.3 },
	spark: { fall: -0.12, sway: 0.2 },
	bat: { fall: 0, sway: 0 }
};

export const particleCount = (density: number, width: number): number =>
	Math.min(MAX_PARTICLES, Math.round((density * width) / 160));

export function createParticles(
	kind: ParticleKind,
	count: number,
	width: number,
	height: number,
	colors: number,
	random: Random
): Particle[] {
	const particles: Particle[] = [];
	for (let n = 0; n < Math.min(count, MAX_PARTICLES); n++) {
		particles.push({
			x: random() * width,
			y: random() * height,
			speed: 0.7 + random() * 0.6,
			sway: random() * 2,
			phase: random() * Math.PI * 2,
			pushX: 0,
			pushY: 0,
			color: Math.floor(random() * colors),
			kind
		});
	}
	return particles;
}

const wrap = (value: number, size: number): number => ((value % size) + size) % size;

export function stepParticles(
	particles: Particle[],
	width: number,
	height: number,
	tick: number,
	pointer: Cell | undefined,
	radius: number,
	random: Random
): void {
	for (const particle of particles) {
		if (pointer) {
			const dx = particle.x - pointer[0];
			const dy = particle.y - pointer[1];
			const distance = Math.hypot(dx, dy);
			if (distance < radius) {
				const away = distance === 0 ? 1 : distance;
				const force = (1 - distance / radius) * PUSH_STRENGTH;
				particle.pushX += (distance === 0 ? 1 : dx / away) * force;
				particle.pushY += (distance === 0 ? -1 : dy / away) * force;
			}
		}
		const motion = MOTIONS[particle.kind];
		const drift = Math.sin(tick * 0.12 * particle.sway + particle.phase) * motion.sway;
		if (particle.kind === 'bat') {
			particle.x += 0.6 * particle.speed + particle.pushX;
			particle.y += Math.sin(tick * 0.2 + particle.phase) * 0.35 + particle.pushY;
		} else {
			particle.x += drift + particle.pushX;
			particle.y += motion.fall * particle.speed + particle.pushY;
		}
		particle.pushX *= IMPULSE_DECAY;
		particle.pushY *= IMPULSE_DECAY;
		particle.x = wrap(particle.x, width);
		if (particle.y >= height || particle.y < -4) {
			particle.y = motion.fall < 0 ? height - 1 : particle.y < 0 ? particle.y + height : 0;
			particle.x = random() * width;
			particle.pushX = 0;
			particle.pushY = 0;
		}
	}
}

const HEART: readonly Cell[] = [[0, 0], [2, 0], [0, 1], [1, 1], [2, 1], [1, 2]];
const LEAF: readonly Cell[] = [[0, 0], [1, 0], [1, 1]];
const PIXEL: readonly Cell[] = [[0, 0]];
const BAT_UP: readonly Cell[] = [[0, 0], [1, 1], [2, 1], [3, 0], [4, 1], [5, 1], [6, 0]];
const BAT_DOWN: readonly Cell[] = [[0, 1], [1, 0], [2, 1], [3, 1], [4, 1], [5, 0], [6, 1]];
const CONFETTI: readonly Cell[] = [[0, 0], [1, 0]];

export function shapeOf(particle: Particle, tick: number): readonly Cell[] {
	switch (particle.kind) {
		case 'heart':
			return HEART;
		case 'leaf':
		case 'petal':
			return LEAF;
		case 'confetti':
			return CONFETTI;
		case 'bat':
			return Math.floor(tick / 3 + particle.phase) % 2 === 0 ? BAT_UP : BAT_DOWN;
		default:
			return PIXEL;
	}
}
