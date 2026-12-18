import { describe, expect, it } from 'vitest';
import {
	EMPTY,
	ROCK,
	countGrains,
	crater,
	createGrid,
	isGrain,
	pour,
	repel,
	segment,
	spawn,
	step,
	terrain,
	terrainTop,
	duneTop,
	dune,
	evict,
	toCell,
	CELL_PX,
	REPEL_RADIUS,
	grainLimit,
	gridSize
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

const grainsWithin = (grid: Uint8Array, width: number, cx: number, cy: number, radius: number) => {
	let count = 0;
	for (let i = 0; i < grid.length; i++) {
		if (!isGrain(grid[i])) continue;
		const x = i % width;
		const y = Math.floor(i / width);
		if ((x - cx) ** 2 + (y - cy) ** 2 <= radius * radius) count++;
	}
	return count;
};

describe('repel', () => {
	it('repel_moves_grains_out_of_the_circle', () => {
		const grid = createGrid(40, 30);
		for (const [dx, dy] of [[0, 0], [1, 0], [-2, 1], [0, 2], [2, -2], [-1, -3], [3, 0], [0, -3]]) {
			grid[(10 + dy) * 40 + 20 + dx] = 1;
		}
		const scattered = countGrains(grid);
		for (let i = 0; i < 40; i++) repel(grid, 40, 30, [20, 10], REPEL_RADIUS, never);
		expect(countGrains(grid)).toBe(scattered);
		expect(grainsWithin(grid, 40, 20, 10, REPEL_RADIUS)).toBe(0);
	});

	it('leaves rock and distant grains alone', () => {
		const grid = createGrid(40, 30);
		grid[10 * 40 + 21] = ROCK;
		grid[2 * 40 + 2] = 3;
		const moved = repel(grid, 40, 30, [20, 10], REPEL_RADIUS, never);
		expect(moved).toBe(0);
		expect(grid[10 * 40 + 21]).toBe(ROCK);
		expect(grid[2 * 40 + 2]).toBe(3);
	});

	it('repelled_grains_fall_back', () => {
		const width = 40;
		const height = 30;
		let grid = createGrid(width, height);
		for (let y = 27; y < height; y++) for (let x = 0; x < width; x++) grid[y * width + x] = ROCK;
		for (let x = 18; x <= 22; x++) grid[26 * width + x] = 1;
		grid[25 * width + 20] = 2;
		const before = countGrains(grid);
		for (let i = 0; i < 10; i++) repel(grid, width, height, [20, 25], REPEL_RADIUS, never);
		for (let i = 0; i < 60; i++) grid = step(grid, width, height, never);
		expect(countGrains(grid)).toBe(before);
		for (let i = 0; i < grid.length; i++) {
			if (!isGrain(grid[i])) continue;
			expect(grid[i + width]).not.toBe(EMPTY);
		}
	});

	it('is deterministic for a given random sequence', () => {
		const make = () => {
			const grid = createGrid(30, 30);
			for (let x = 12; x <= 18; x++) grid[15 * 30 + x] = 1;
			let value = 0;
			const random = () => ((value += 0.37) % 1);
			for (let i = 0; i < 6; i++) repel(grid, 30, 30, [15, 15], 5, random);
			return Array.from(grid).join(',');
		};
		expect(make()).toBe(make());
	});
});

describe('layout helpers', () => {
	it('derives the grid from the section size and clamps it', () => {
		expect(gridSize(1280, 800)).toEqual([1280 / CELL_PX, 100]);
		expect(gridSize(10, 10)).toEqual([40, 30]);
		expect(gridSize(9999, 9999)).toEqual([240, 140]);
		expect(gridSize(390, 844)).toEqual([49, 106]);
	});

	it('scales the grain limit with the width', () => {
		expect(grainLimit(160)).toBe(1200);
		expect(grainLimit(240)).toBe(1800);
	});

	it('keeps the terrain surface near the bottom', () => {
		for (let x = 0; x < 200; x++) {
			const top = terrainTop(x, 90);
			expect(top).toBeGreaterThan(70);
			expect(top).toBeLessThan(90);
		}
	});
});

describe('dune', () => {
	const build = (width: number, height: number) => {
		const grid = createGrid(width, height);
		terrain(grid, width, height);
		dune(grid, width, height, never);
		return grid;
	};

	it('piles sand on top of the rock in every column', () => {
		const grid = build(160, 90);
		for (let x = 0; x < 160; x++) {
			const top = duneTop(x, 160, 90);
			expect(top).toBeLessThan(terrainTop(x, 90) - 1);
			for (let y = top; y < terrainTop(x, 90); y++) expect(isGrain(grid[y * 160 + x])).toBe(true);
			expect(grid[(top - 1) * 160 + x]).toBe(EMPTY);
		}
	});

	it('peaks in the middle of the width', () => {
		const middle = terrainTop(80, 90) - duneTop(80, 160, 90);
		const edge = terrainTop(4, 90) - duneTop(4, 160, 90);
		expect(middle).toBeGreaterThanOrEqual(8);
		expect(edge).toBeLessThan(middle);
	});

	it('rises to about a third of the grid height and keeps the rock intact', () => {
		for (const [width, height] of [[160, 90], [240, 140], [163, 103]]) {
			const grid = build(width, height);
			const peak = terrainTop(width / 2, height) - duneTop(width / 2, width, height);
			expect(peak).toBeGreaterThanOrEqual(Math.round(height * 0.33));
			expect(grid[(height - 1) * width]).toBe(ROCK);
		}
		const narrow = build(49, 106);
		expect(narrow[105 * 49]).toBe(ROCK);
	});

	it('survives the pointer repel with a visible hollow', () => {
		const grid = build(160, 90);
		const center: [number, number] = [80, duneTop(80, 160, 90) + 3];
		repel(grid, 160, 90, center, REPEL_RADIUS, never);
		repel(grid, 160, 90, center, REPEL_RADIUS, never);
		expect(grid[center[1] * 160 + center[0]]).toBe(EMPTY);
	});
});

describe('evict', () => {
	const pile = () => {
		const grid = createGrid(60, 40);
		terrain(grid, 60, 40);
		dune(grid, 60, 40, never);
		return grid;
	};
	const inCircle = (x: number, y: number, c: readonly [number, number], r: number) =>
		(x - c[0]) ** 2 + (y - c[1]) ** 2 <= r * r;

	it('empties the circle of grains and keeps every grain', () => {
		const grid = pile();
		const center: [number, number] = [30, 20];
		const before = countGrains(grid);
		evict(grid, 60, 40, center, REPEL_RADIUS);
		expect(countGrains(grid)).toBe(before);
		for (let y = 0; y < 40; y++) {
			for (let x = 0; x < 60; x++) {
				if (inCircle(x, y, center, REPEL_RADIUS)) expect(isGrain(grid[y * 60 + x])).toBe(false);
			}
		}
	});

	it('works next to the border', () => {
		const grid = pile();
		const before = countGrains(grid);
		evict(grid, 60, 40, [0, 25], REPEL_RADIUS);
		expect(countGrains(grid)).toBe(before);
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
