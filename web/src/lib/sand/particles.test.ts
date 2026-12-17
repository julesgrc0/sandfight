import { describe, expect, it } from 'vitest';
import {
	MAX_PARTICLES,
	createParticles,
	particleCount,
	shapeOf,
	stepParticles,
	type Particle
} from './particles';

const never = () => 0.5;

const snowflake = (x: number, y: number): Particle => ({
	x,
	y,
	speed: 1,
	sway: 0,
	phase: 0,
	pushX: 0,
	pushY: 0,
	color: 0,
	kind: 'snow'
});

describe('particleCount', () => {
	it('scales with the width and never exceeds the cap', () => {
		expect(particleCount(70, 160)).toBe(70);
		expect(particleCount(70, 80)).toBe(35);
		expect(particleCount(80, 240)).toBe(MAX_PARTICLES);
		expect(particleCount(0, 160)).toBe(0);
	});

	it('createParticles respects the cap and the color count', () => {
		const list = createParticles('snow', 500, 100, 60, 2, () => 0.99);
		expect(list.length).toBe(MAX_PARTICLES);
		expect(list.every((particle) => particle.color < 2)).toBe(true);
	});
});

describe('stepParticles', () => {
	it('lets particles fall without a pointer', () => {
		const list = [snowflake(10, 10)];
		for (let tick = 0; tick < 10; tick++) stepParticles(list, 60, 60, tick, undefined, 7, never);
		expect(list[0].y).toBeGreaterThan(13);
	});

	it('particles_are_pushed_away_from_the_pointer', () => {
		const list = [snowflake(32, 30)];
		const before = Math.hypot(list[0].x - 30, list[0].y - 30);
		for (let tick = 0; tick < 4; tick++) stepParticles(list, 80, 80, tick, [30, 30], 7, never);
		expect(Math.hypot(list[0].x - 30, list[0].y - 30)).toBeGreaterThan(before + 2);
	});

	it('ignores particles outside the circle', () => {
		const list = [snowflake(50, 30)];
		stepParticles(list, 80, 80, 0, [30, 30], 7, never);
		expect(list[0].pushX).toBe(0);
		expect(list[0].pushY).toBe(0);
	});

	it('particles_fall_again_after_the_push', () => {
		const list = [snowflake(31, 30)];
		for (let tick = 0; tick < 3; tick++) stepParticles(list, 80, 80, tick, [30, 30], 7, never);
		for (let tick = 3; tick < 40; tick++) stepParticles(list, 80, 80, tick, undefined, 7, never);
		expect(Math.abs(list[0].pushX)).toBeLessThan(0.01);
		expect(Math.abs(list[0].pushY)).toBeLessThan(0.01);
		const resting = list[0].y;
		stepParticles(list, 80, 80, 40, undefined, 7, never);
		expect(list[0].y).toBeGreaterThan(resting);
	});

	it('recycles particles that leave the bottom', () => {
		const list = [snowflake(10, 58)];
		for (let tick = 0; tick < 20; tick++) stepParticles(list, 60, 60, tick, undefined, 7, never);
		expect(list[0].y).toBeLessThan(60);
		expect(list[0].y).toBeGreaterThanOrEqual(0);
	});

	it('wraps horizontally', () => {
		const list = [{ ...snowflake(59.9, 10), kind: 'bat' as const }];
		stepParticles(list, 60, 60, 0, undefined, 7, never);
		expect(list[0].x).toBeLessThan(60);
		expect(list[0].x).toBeGreaterThanOrEqual(0);
	});
});

describe('shapeOf', () => {
	it('draws a single pixel for snow and animates bats', () => {
		expect(shapeOf(snowflake(0, 0), 0)).toEqual([[0, 0]]);
		const bat = { ...snowflake(0, 0), kind: 'bat' as const };
		expect(shapeOf(bat, 0)).not.toEqual(shapeOf(bat, 3));
	});
});
