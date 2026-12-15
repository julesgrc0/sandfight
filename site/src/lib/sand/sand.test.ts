import { describe, expect, it } from 'vitest';
import {
	EMPTY,
	ROCK,
	countGrains,
	crater,
	createGrid,
	isGrain,
	pour,
	segment,
	spawn,
	step,
	terrain,
	toCell
} from './sand';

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

describe('segment', () => {
	it('returns a single cell for a point', () => {
		expect(segment(2, 3, 2, 3)).toEqual([[2, 3]]);
	});

	it('joins two distant points without holes', () => {
		const cells = segment(0, 0, 9, 3);
		expect(cells[0]).toEqual([0, 0]);
		expect(cells[cells.length - 1]).toEqual([9, 3]);
		for (let i = 1; i < cells.length; i++) {
			expect(Math.abs(cells[i][0] - cells[i - 1][0])).toBeLessThanOrEqual(1);
			expect(Math.abs(cells[i][1] - cells[i - 1][1])).toBeLessThanOrEqual(1);
		}
	});

	it('works in reverse direction', () => {
		const cells = segment(5, 5, 1, 2);
		expect(cells[0]).toEqual([5, 5]);
		expect(cells[cells.length - 1]).toEqual([1, 2]);
	});
});

describe('pour', () => {
	it('places grains on empty cells only and ignores out of bounds', () => {
		const grid = createGrid(4, 4);
		grid[1] = ROCK;
		const placed = pour(grid, 4, 4, [[0, 0], [1, 0], [9, 9], [-1, 0]], never);
		expect(placed).toBe(1);
		expect(isGrain(grid[0])).toBe(true);
		expect(grid[1]).toBe(ROCK);
	});

	it('stops at the grain limit', () => {
		const grid = createGrid(10, 2);
		const cells = segment(0, 0, 9, 0);
		expect(pour(grid, 10, 2, cells, never, 4)).toBe(4);
		expect(countGrains(grid)).toBe(4);
		expect(pour(grid, 10, 2, cells, never, 4)).toBe(0);
	});
});

describe('crater', () => {
	it('empties cells within the radius and keeps the others', () => {
		const grid = createGrid(20, 20);
		for (let y = 10; y < 20; y++) for (let x = 0; x < 20; x++) grid[y * 20 + x] = ROCK;
		crater(grid, 20, 20, 10, 12, 3, () => 0.9);
		expect(grid[12 * 20 + 10]).toBe(EMPTY);
		expect(grid[12 * 20 + 13]).toBe(EMPTY);
		expect(grid[12 * 20 + 14]).toBe(ROCK);
		expect(grid[19 * 20 + 0]).toBe(ROCK);
	});

	it('throws some grains above the crater and respects the limit', () => {
		const grid = createGrid(30, 30);
		for (let y = 15; y < 30; y++) for (let x = 0; x < 30; x++) grid[y * 30 + x] = ROCK;
		const thrown = crater(grid, 30, 30, 15, 20, 5, () => 0.2);
		expect(thrown).toBeGreaterThan(0);
		expect(countGrains(grid)).toBe(thrown);
		const small = createGrid(30, 30);
		for (let y = 15; y < 30; y++) for (let x = 0; x < 30; x++) small[y * 30 + x] = ROCK;
		crater(small, 30, 30, 15, 20, 5, () => 0.2, 3);
		expect(countGrains(small)).toBeLessThanOrEqual(3);
	});
});

describe('toCell', () => {
	it('maps and clamps pointer coordinates', () => {
		const box = { left: 100, top: 50, width: 320, height: 180 };
		expect(toCell(260, 140, box, 160, 90)).toEqual([80, 45]);
		expect(toCell(0, 0, box, 160, 90)).toEqual([0, 0]);
		expect(toCell(9999, 9999, box, 160, 90)).toEqual([159, 89]);
	});
});
