export const EMPTY = 0;
export const ROCK = 255;
export const GRAIN_COLORS = ['#ffd23f', '#ff8a1f', '#e8b04a', '#c98a2b'] as const;
export const ROCK_COLOR = '#3d3647';

export type Random = () => number;

export const createGrid = (width: number, height: number): Uint8Array =>
	new Uint8Array(width * height);

export const isGrain = (cell: number): boolean => cell !== EMPTY && cell !== ROCK;

export function step(grid: Uint8Array, width: number, height: number, random: Random): Uint8Array {
	const next = grid.slice();
	for (let y = height - 1; y >= 0; y--) {
		for (let x = 0; x < width; x++) {
			const index = y * width + x;
			const cell = next[index];
			if (!isGrain(cell)) continue;
			if (y === height - 1) {
				next[index] = EMPTY;
				continue;
			}
			const below = index + width;
			if (next[below] === EMPTY) {
				next[below] = cell;
				next[index] = EMPTY;
				continue;
			}
			const direction = random() < 0.5 ? -1 : 1;
			for (const side of [direction, -direction]) {
				const nx = x + side;
				if (nx < 0 || nx >= width) {
					next[index] = EMPTY;
					break;
				}
				const target = below + side;
				if (next[target] === EMPTY && next[index + side] === EMPTY) {
					next[target] = cell;
					next[index] = EMPTY;
					break;
				}
			}
		}
	}
	return next;
}

export function terrain(grid: Uint8Array, width: number, height: number): void {
	for (let x = 0; x < width; x++) {
		const ridge = Math.sin(x / 11) * 4 + Math.sin(x / 4.3) * 1.5;
		const top = Math.floor(height - 8 + ridge);
		for (let y = Math.max(top, 0); y < height; y++) {
			grid[y * width + x] = ROCK;
		}
	}
}

export function spawn(grid: Uint8Array, width: number, count: number, random: Random): void {
	for (let n = 0; n < count; n++) {
		const x = Math.floor(random() * width);
		if (grid[x] === EMPTY) {
			grid[x] = 1 + Math.floor(random() * GRAIN_COLORS.length);
		}
	}
}

export const MAX_GRAINS = 1200;

export type Cell = readonly [number, number];

export function segment(x0: number, y0: number, x1: number, y1: number): Cell[] {
	const cells: Cell[] = [];
	const dx = Math.abs(x1 - x0);
	const dy = Math.abs(y1 - y0);
	const sx = x0 < x1 ? 1 : -1;
	const sy = y0 < y1 ? 1 : -1;
	let error = dx - dy;
	let x = x0;
	let y = y0;
	for (;;) {
		cells.push([x, y]);
		if (x === x1 && y === y1) break;
		const doubled = error * 2;
		if (doubled > -dy) {
			error -= dy;
			x += sx;
		}
		if (doubled < dx) {
			error += dx;
			y += sy;
		}
	}
	return cells;
}

export function countGrains(grid: Uint8Array): number {
	let count = 0;
	for (let i = 0; i < grid.length; i++) if (isGrain(grid[i])) count++;
	return count;
}

const randomColor = (random: Random): number => 1 + Math.floor(random() * GRAIN_COLORS.length);

const inside = (x: number, y: number, width: number, height: number): boolean =>
	x >= 0 && x < width && y >= 0 && y < height;

export function pour(
	grid: Uint8Array,
	width: number,
	height: number,
	cells: readonly Cell[],
	random: Random,
	limit: number = MAX_GRAINS
): number {
	let room = limit - countGrains(grid);
	let placed = 0;
	for (const [x, y] of cells) {
		if (room <= 0) break;
		if (!inside(x, y, width, height) || grid[y * width + x] !== EMPTY) continue;
		grid[y * width + x] = randomColor(random);
		room--;
		placed++;
	}
	return placed;
}

export function crater(
	grid: Uint8Array,
	width: number,
	height: number,
	cx: number,
	cy: number,
	radius: number,
	random: Random,
	limit: number = MAX_GRAINS
): number {
	const removed: Cell[] = [];
	for (let y = cy - radius; y <= cy + radius; y++) {
		for (let x = cx - radius; x <= cx + radius; x++) {
			if (!inside(x, y, width, height)) continue;
			if ((x - cx) ** 2 + (y - cy) ** 2 > radius * radius) continue;
			const index = y * width + x;
			if (grid[index] === EMPTY) continue;
			grid[index] = EMPTY;
			removed.push([x, y]);
		}
	}
	const debris: Cell[] = [];
	for (const [x] of removed) {
		if (random() >= 0.35) continue;
		const lift = radius + 1 + Math.floor(random() * radius * 2);
		debris.push([x + Math.floor(random() * 5) - 2, cy - lift]);
	}
	return pour(grid, width, height, debris, random, limit);
}

export function toCell(
	clientX: number,
	clientY: number,
	box: { left: number; top: number; width: number; height: number },
	width: number,
	height: number
): Cell {
	const x = Math.floor(((clientX - box.left) / box.width) * width);
	const y = Math.floor(((clientY - box.top) / box.height) * height);
	return [Math.min(Math.max(x, 0), width - 1), Math.min(Math.max(y, 0), height - 1)];
}
