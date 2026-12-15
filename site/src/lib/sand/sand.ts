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
