import { describe, expect, it } from 'vitest';
import { EMPTY, ROCK, createGrid, isGrain, spawn, step, terrain } from './sand';

const never = () => 0.9;

describe('step', () => {
	it('lets a grain fall by one row', () => {
		const grid = createGrid(3, 4);
		grid[1] = 1;
		const next = step(grid, 3, 4, never);
		expect(next[1]).toBe(EMPTY);
		expect(next[4]).toBe(1);
	});

	it('does not mutate its input', () => {
		const grid = createGrid(3, 4);
		grid[1] = 1;
		step(grid, 3, 4, never);
		expect(grid[1]).toBe(1);
	});

	it('stacks a grain on rock when diagonals are blocked', () => {
		const grid = createGrid(3, 3);
		grid[1] = 2;
		for (let x = 0; x < 3; x++) grid[2 * 3 + x] = ROCK;
		grid[3] = ROCK;
		grid[4] = ROCK;
		grid[5] = ROCK;
		const next = step(grid, 3, 3, never);
		expect(next[1]).toBe(2);
	});

	it('slides diagonally over a pile', () => {
		const grid = createGrid(3, 3);
		grid[1] = 1;
		grid[4] = ROCK;
		for (let x = 0; x < 3; x++) grid[6 + x] = ROCK;
		const next = step(grid, 3, 3, () => 0.1);
		expect(next[1]).toBe(EMPTY);
		expect(next[3]).toBe(1);
	});

	it('removes grains that reach the last row', () => {
		const grid = createGrid(2, 2);
		grid[2] = 1;
		const next = step(grid, 2, 2, never);
		expect(next.every((cell) => cell === EMPTY)).toBe(true);
	});

	it('is deterministic for a given random sequence', () => {
		const make = () => {
			let seed = 7;
			return () => {
				seed = (seed * 1103515245 + 12345) & 0x7fffffff;
				return seed / 0x7fffffff;
			};
		};
		const run = () => {
			const random = make();
			let grid = createGrid(20, 20);
			terrain(grid, 20, 20);
			for (let i = 0; i < 40; i++) {
				spawn(grid, 20, 3, random);
				grid = step(grid, 20, 20, random);
			}
			return Array.from(grid).join(',');
		};
		expect(run()).toBe(run());
	});

	it('conserves rock cells', () => {
		let grid = createGrid(16, 16);
		terrain(grid, 16, 16);
		const rocks = grid.filter((cell) => cell === ROCK).length;
		for (let i = 0; i < 30; i++) {
			spawn(grid, 16, 2, never);
			grid = step(grid, 16, 16, never);
		}
		expect(grid.filter((cell) => cell === ROCK).length).toBe(rocks);
		expect(grid.some(isGrain)).toBe(true);
	});
});
