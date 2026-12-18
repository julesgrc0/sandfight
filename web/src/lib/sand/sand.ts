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

export const terrainTop = (x: number, height: number): number => {
	const ridge = Math.sin(x / 11) * 4 + Math.sin(x / 4.3) * 1.5;
	return Math.floor(height - 8 + ridge);
};

export function terrain(grid: Uint8Array, width: number, height: number): void {
	for (let x = 0; x < width; x++) {
		for (let y = Math.max(terrainTop(x, height), 0); y < height; y++) {
			grid[y * width + x] = ROCK;
		}
	}
}

export const DUNE_BASE = 3;
export const DUNE_HEIGHT_RATIO = 0.35;
export const DUNE_WIDTH_RATIO = 0.3;

const duneDepth = (x: number, width: number, height: number): number => {
	const peak = Math.min(
		Math.round(height * DUNE_HEIGHT_RATIO),
		Math.round(width * DUNE_WIDTH_RATIO)
	);
	const bell = Math.max(0, Math.cos((Math.PI * (x - width / 2)) / (width * 0.9)));
	return DUNE_BASE + Math.round((peak - DUNE_BASE) * bell * bell);
};

export const duneTop = (x: number, width: number, height: number): number =>
	terrainTop(x, height) - duneDepth(x, width, height);

export function dune(grid: Uint8Array, width: number, height: number, random: Random): void {
	for (let x = 0; x < width; x++) {
		for (let y = Math.max(duneTop(x, width, height), 0); y < terrainTop(x, height); y++) {
			grid[y * width + x] = 1 + Math.floor(random() * GRAIN_COLORS.length);
		}
	}
}

export const CELL_PX = 8;
export const MIN_GRID: Cell = [40, 30];
export const MAX_GRID: Cell = [240, 140];

const clamp = (value: number, low: number, high: number): number =>
	Math.min(Math.max(value, low), high);

export function gridSize(widthPx: number, heightPx: number, cellPx: number = CELL_PX): Cell {
	return [
		clamp(Math.round(widthPx / cellPx), MIN_GRID[0], MAX_GRID[0]),
		clamp(Math.round(heightPx / cellPx), MIN_GRID[1], MAX_GRID[1])
	];
}

export const REFERENCE_WIDTH = 160;

export const grainLimit = (width: number): number =>
	Math.round((MAX_GRAINS * width) / REFERENCE_WIDTH);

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

export const REPEL_RADIUS = 10;

export function repel(
	grid: Uint8Array,
	width: number,
	height: number,
	center: Cell,
	radius: number,
	random: Random
): number {
	const [cx, cy] = center;
	const inCircle: { index: number; distance: number }[] = [];
	for (let y = cy - radius; y <= cy + radius; y++) {
		for (let x = cx - radius; x <= cx + radius; x++) {
			if (!inside(x, y, width, height)) continue;
			const distance = (x - cx) ** 2 + (y - cy) ** 2;
			if (distance > radius * radius) continue;
			const index = y * width + x;
			if (isGrain(grid[index])) inCircle.push({ index, distance });
		}
	}
	inCircle.sort((a, b) => b.distance - a.distance || a.index - b.index);
	let moved = 0;
	for (const { index } of inCircle) {
		const x = index % width;
		const y = Math.floor(index / width);
		const side = random() < 0.5 ? -1 : 1;
		const sx = Math.sign(x - cx) || side;
		const sy = Math.sign(y - cy) || side;
		const horizontal = Math.abs(x - cx) >= Math.abs(y - cy);
		const options: Cell[] = horizontal
			? [[sx, 0], [sx, sy], [0, sy], [sx, -1]]
			: [[0, sy], [sx, sy], [sx, 0], [sx, -1]];
		for (const [dx, dy] of options) {
			const nx = x + dx;
			const ny = y + dy;
			if (!inside(nx, ny, width, height) || grid[ny * width + nx] !== EMPTY) continue;
			grid[ny * width + nx] = grid[index];
			grid[index] = EMPTY;
			moved++;
			break;
		}
	}
	return moved;
}

const EVICT_SPREAD = 14;

export function evict(
	grid: Uint8Array,
	width: number,
	height: number,
	center: Cell,
	radius: number
): number {
	const [cx, cy] = center;
	const stuck: number[] = [];
	for (let y = cy - radius; y <= cy + radius; y++) {
		for (let x = cx - radius; x <= cx + radius; x++) {
			if (!inside(x, y, width, height) || (x - cx) ** 2 + (y - cy) ** 2 > radius * radius) continue;
			if (isGrain(grid[y * width + x])) stuck.push(y * width + x);
		}
	}
	const surfaces = new Map<number, number>();
	for (let offset = radius + 1; offset <= radius + EVICT_SPREAD; offset++) {
		for (const column of [cx - offset, cx + offset]) {
			if (column < 0 || column >= width) continue;
			let surface = 0;
			while (surface < height && grid[surface * width + column] === EMPTY) surface++;
			surfaces.set(column, surface);
		}
	}
	let relocated = 0;
	for (const index of stuck) {
		let best = -1;
		let bestSurface = 0;
		for (const [column, surface] of surfaces) {
			if (surface > bestSurface) {
				best = column;
				bestSurface = surface;
			}
		}
		if (best < 0) continue;
		grid[(bestSurface - 1) * width + best] = grid[index];
		grid[index] = EMPTY;
		surfaces.set(best, bestSurface - 1);
		relocated++;
	}
	return relocated;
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
