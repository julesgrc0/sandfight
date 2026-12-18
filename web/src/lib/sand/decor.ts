import { duneTop, segment, terrainTop, type Cell, type Random } from './sand';
import { heroLook, type HeroLook } from './look';
import { THEME_NAMES, type ThemeName } from '../season';

export type Decor = {
	width: number;
	height: number;
	cells: Uint8Array;
	palette: string[];
	trees: Cell[];
};

export const seededRandom = (seed: number): Random => {
	let state = seed >>> 0;
	return () => {
		state = (state + 0x6d2b79f5) >>> 0;
		let value = state;
		value = Math.imul(value ^ (value >>> 15), value | 1);
		value ^= value + Math.imul(value ^ (value >>> 7), value | 61);
		return ((value ^ (value >>> 14)) >>> 0) / 4294967296;
	};
};

export const themeSeed = (name: ThemeName): number => THEME_NAMES.indexOf(name) * 7919 + 17;

class Painter {
	readonly cells: Uint8Array;
	readonly palette: string[] = ['#000000'];

	constructor(
		readonly width: number,
		readonly height: number
	) {
		this.cells = new Uint8Array(width * height);
	}

	colorIndex(hex: string): number {
		const found = this.palette.indexOf(hex);
		if (found >= 0) return found;
		this.palette.push(hex);
		return this.palette.length - 1;
	}

	put(x: number, y: number, hex: string): void {
		if (x < 0 || x >= this.width || y < 0 || y >= this.height) return;
		this.cells[y * this.width + x] = this.colorIndex(hex);
	}

	at(x: number, y: number): number {
		if (x < 0 || x >= this.width || y < 0 || y >= this.height) return 0;
		return this.cells[y * this.width + x];
	}

	disc(cx: number, cy: number, radius: number, pick: (x: number, y: number) => string): void {
		for (let y = cy - radius; y <= cy + radius; y++) {
			for (let x = cx - radius; x <= cx + radius; x++) {
				if ((x - cx) ** 2 + (y - cy) ** 2 <= radius * radius + radius) this.put(x, y, pick(x, y));
			}
		}
	}

	line(from: Cell, to: Cell, hex: string): void {
		for (const [x, y] of segment(from[0], from[1], to[0], to[1])) this.put(x, y, hex);
	}
}

const SNOW = '#fafcff';
const SNOW_SHADE = '#cfdcea';

function roundTree(painter: Painter, look: HeroLook, x: number, base: number, size: number): void {
	const trunkHeight = Math.max(3, Math.round(size * 0.4));
	for (let y = base - trunkHeight; y < base; y++) {
		painter.put(x, y, look.trunk);
		painter.put(x + 1, y, look.trunk);
	}
	const radius = Math.max(3, Math.round(size * 0.34));
	const centerY = base - trunkHeight - radius + 2;
	painter.disc(x, centerY, radius, (px, py) =>
		(px * 3 + py * 5) % 4 === 0 || px - x + (py - centerY) < -radius
			? look.foliage[1]
			: look.foliage[0]
	);
}

function pineTree(painter: Painter, look: HeroLook, x: number, base: number, size: number): void {
	const trunkHeight = Math.max(2, Math.round(size * 0.18));
	for (let y = base - trunkHeight; y < base; y++) painter.put(x, y, look.trunk);
	const top = base - size;
	const bottom = base - trunkHeight;
	const tiers = 3;
	const tierHeight = Math.ceil((bottom - top) / tiers);
	for (let tier = 0; tier < tiers; tier++) {
		const start = top + tier * (tierHeight - 1);
		for (let row = 0; row < tierHeight + 1; row++) {
			const y = start + row;
			if (y >= bottom) break;
			const half = Math.floor((row + 1) * (0.6 + tier * 0.25)) + (tier > 0 ? 1 : 0);
			for (let dx = -half; dx <= half; dx++) {
				const lit = (dx + row + tier) % 3 === 0;
				painter.put(x + dx, y, lit ? look.foliage[1] : look.foliage[0]);
			}
		}
	}
	if (!look.snow) return;
	for (let y = top; y < bottom; y++) {
		for (let dx = -size; dx <= size; dx++) {
			const covered = painter.at(x + dx, y) !== 0;
			const exposed = painter.at(x + dx, y - 1) === 0;
			if (covered && exposed) painter.put(x + dx, y, SNOW);
			else if (covered && painter.at(x + dx - 1, y) === 0 && (y + dx) % 2 === 0) {
				painter.put(x + dx, y, SNOW_SHADE);
			}
		}
	}
}

function bareTree(
	painter: Painter,
	look: HeroLook,
	x: number,
	base: number,
	size: number,
	random: Random
): void {
	const lean = Math.round((random() - 0.5) * 4);
	const topY = base - size;
	painter.line([x, base], [x + lean, topY], look.trunk);
	painter.line([x + 1, base], [x + 1 + lean, topY + 2], look.trunk);
	const branches = 3 + Math.floor(random() * 2);
	for (let branch = 0; branch < branches; branch++) {
		const along = (branch + 1) / (branches + 1);
		const startX = Math.round(x + lean * along);
		const startY = Math.round(base - size * along);
		const direction = branch % 2 === 0 ? -1 : 1;
		const reach = 3 + Math.floor(random() * 4);
		painter.line([startX, startY], [startX + direction * reach, startY - 2 - Math.floor(random() * 3)], look.trunk);
	}
}

function paintTree(
	painter: Painter,
	look: HeroLook,
	x: number,
	base: number,
	size: number,
	random: Random
): void {
	if (look.tree === 'pine') pineTree(painter, look, x, base, size);
	else if (look.tree === 'bare') bareTree(painter, look, x, base, size, random);
	else roundTree(painter, look, x, base, size);
}

function paintGarland(painter: Painter, look: HeroLook, random: Random): void {
	if (!look.garland || look.garlandColors.length === 0) return;
	const segmentWidth = Math.max(16, Math.round(painter.width / 6));
	const wire = '#524a5e';
	let light = Math.floor(random() * look.garlandColors.length);
	for (let x = 0; x < painter.width; x++) {
		const phase = (x % segmentWidth) / segmentWidth;
		const y = 2 + Math.round(Math.sin(phase * Math.PI) * 4);
		painter.put(x, y, wire);
		if (x % 4 !== 2) continue;
		const color = look.garlandColors[light % look.garlandColors.length];
		light++;
		if (look.garland === 'lights') {
			painter.put(x, y + 1, color);
			painter.put(x, y + 2, color);
		} else {
			for (let row = 1; row <= 3; row++) {
				for (let dx = -(3 - row); dx <= 3 - row; dx++) painter.put(x + dx, y + row, color);
			}
		}
	}
}

function paintSky(painter: Painter, look: HeroLook, random: Random): void {
	const { width, height } = painter;
	const narrow = width < 100;
	const bodyX = (ratio: number, radius: number): number =>
		narrow ? width - radius - 4 : Math.round(width * ratio);
	const bodyY = (ratio: number, radius: number): number =>
		narrow ? radius + 4 : Math.round(height * ratio);
	if (look.sun) {
		const radius = narrow ? 3 : 4;
		const cx = bodyX(0.84, radius);
		const cy = bodyY(0.2, radius);
		painter.disc(cx, cy, radius, () => look.sun ?? '#ffd23f');
		if (!narrow) {
			for (const [dx, dy] of [[0, -7], [0, 7], [-7, 0], [7, 0], [5, 5], [-5, -5], [5, -5], [-5, 5]]) {
				painter.put(cx + dx, cy + dy, look.sun);
			}
		}
	}
	if (look.moon) {
		const radius = narrow ? 4 : 7;
		const cx = bodyX(0.8, radius);
		const cy = bodyY(0.22, radius);
		painter.disc(cx, cy, radius, () => look.moon ?? '#f0a040');
		painter.put(cx - 2, cy - 1, '#d88830');
		painter.put(cx + 2, cy + 2 > cy + radius ? cy + 1 : cy + 2, '#d88830');
		painter.put(cx + 1, cy - 3, '#d88830');
	}
	if (look.stars) {
		for (let n = 0; n < Math.round(width / 5); n++) {
			painter.put(Math.floor(random() * width), Math.floor(random() * height * 0.5), '#fffaf0');
		}
	}
}

function pumpkin(painter: Painter, x: number, bottom: number): void {
	const halves = [2, 3, 3, 3, 2];
	halves.forEach((half, row) => {
		const y = bottom - halves.length + 1 + row;
		for (let dx = -half; dx <= half; dx++) {
			painter.put(x + dx, y, Math.abs(dx) === 2 || (dx === 0 && row > 0) ? '#c85a14' : '#f0801e');
		}
	});
	const top = bottom - halves.length + 1;
	painter.put(x, top - 1, '#3a6a2a');
	painter.put(x + 1, top - 2, '#3a6a2a');
	painter.put(x - 1, top + 1, '#1c1226');
	painter.put(x + 1, top + 1, '#1c1226');
	for (let dx = -1; dx <= 1; dx++) painter.put(x + dx, top + 3, '#1c1226');
}

function paintPumpkins(painter: Painter, look: HeroLook, random: Random): void {
	if (!look.pumpkins) return;
	const { width, height } = painter;
	const spacing = Math.max(14, Math.round(width / 8));
	for (let x = Math.round(spacing / 2); x < width - 4; x += spacing) {
		const jitter = Math.floor((random() - 0.5) * spacing * 0.5);
		const pumpkinX = Math.min(Math.max(x + jitter, 4), width - 5);
		pumpkin(painter, pumpkinX, duneTop(pumpkinX, width, height) + 1);
	}
}

function paintGround(painter: Painter, look: HeroLook, random: Random): void {
	const { width, height } = painter;
	for (let x = 0; x < width; x++) {
		const top = duneTop(x, width, height);
		if (look.flowers.length > 0 && random() < 0.16) {
			const color = look.flowers[Math.floor(random() * look.flowers.length)];
			painter.put(x, top - 1, '#3a8a3a');
			painter.put(x, top - 2, color);
		}
		if (look.eggs.length > 0 && random() < 0.05) {
			const color = look.eggs[Math.floor(random() * look.eggs.length)];
			painter.put(x, top - 1, color);
			painter.put(x + 1, top - 1, color);
			painter.put(x, top - 2, color);
			painter.put(x + 1, top - 2, '#fffaf0');
		}
	}
}

export function buildDecor(name: ThemeName, width: number, height: number): Decor {
	const look = heroLook(name);
	const random = seededRandom(themeSeed(name));
	const painter = new Painter(width, height);
	paintSky(painter, look, random);
	const trees: Cell[] = [];
	const spacing = Math.max(12, Math.round(width / 11));
	const scale = Math.min(Math.max(height / 90, 0.7), 1.6);
	for (let x = Math.round(spacing / 2); x < width - 3; x += spacing) {
		const jitter = Math.floor((random() - 0.5) * spacing * 0.6);
		const treeX = Math.min(Math.max(x + jitter, 4), width - 6);
		const base = terrainTop(treeX, height) + 1;
		const size = Math.round((14 + random() * 10) * scale);
		paintTree(painter, look, treeX, base, size, random);
		trees.push([treeX, base]);
	}
	paintGround(painter, look, random);
	paintPumpkins(painter, look, random);
	paintGarland(painter, look, random);
	return { width, height, cells: painter.cells, palette: painter.palette, trees };
}
