import { describe, expect, it } from 'vitest';
import { THEME_NAMES } from '../season';
import { buildDecor, seededRandom, themeSeed } from './decor';
import { heroLook } from './look';
import { terrainTop } from './sand';

const luminance = (hex: string): number => {
	const value = parseInt(hex.slice(1), 16);
	return (0.299 * ((value >> 16) & 255) + 0.587 * ((value >> 8) & 255) + 0.114 * (value & 255)) / 255;
};

const colorsOf = (name: (typeof THEME_NAMES)[number], width = 160, height = 90): Set<string> => {
	const decor = buildDecor(name, width, height);
	const used = new Set<string>();
	for (const cell of decor.cells) if (cell !== 0) used.add(decor.palette[cell].toLowerCase());
	return used;
};

describe('seededRandom', () => {
	it('is deterministic and stays in [0, 1)', () => {
		const first = seededRandom(5);
		const second = seededRandom(5);
		for (let i = 0; i < 50; i++) {
			const value = first();
			expect(value).toBe(second());
			expect(value).toBeGreaterThanOrEqual(0);
			expect(value).toBeLessThan(1);
		}
		expect(new Set(THEME_NAMES.map(themeSeed)).size).toBe(THEME_NAMES.length);
	});
});

describe('buildDecor', () => {
	it('is deterministic per theme', () => {
		for (const name of THEME_NAMES) {
			const a = buildDecor(name, 120, 70);
			const b = buildDecor(name, 120, 70);
			expect(Array.from(a.cells)).toEqual(Array.from(b.cells));
			expect(a.palette).toEqual(b.palette);
		}
	});

	it('draws trees standing on the terrain for every theme', () => {
		for (const name of THEME_NAMES) {
			const decor = buildDecor(name, 160, 90);
			expect(decor.trees.length).toBeGreaterThanOrEqual(5);
			for (const [x, base] of decor.trees) {
				expect(base).toBe(terrainTop(x, 90) + 1);
				expect(decor.cells.some((cell, index) => cell !== 0 && index % 160 === x)).toBe(true);
			}
		}
	});

	it('keeps the palette small and indices valid', () => {
		for (const name of THEME_NAMES) {
			const decor = buildDecor(name, 160, 90);
			expect(decor.palette.length).toBeLessThanOrEqual(32);
			expect(decor.cells.every((cell) => cell < decor.palette.length)).toBe(true);
		}
	});

	it('covers snow on the winter pines only', () => {
		expect(colorsOf('hiver').has('#fafcff')).toBe(true);
		expect(colorsOf('noel').has('#fafcff')).toBe(true);
		expect(colorsOf('ete').has('#fafcff')).toBe(false);
		expect(colorsOf('automne').has('#fafcff')).toBe(false);
	});

	it('uses the game palette per season', () => {
		expect(colorsOf('ete').has('#22682c')).toBe(true);
		expect(colorsOf('automne').has('#e88030')).toBe(true);
		expect(colorsOf('printemps').has('#469640')).toBe(true);
	});

	it('hangs a garland for noel and bunting for the national day', () => {
		const lights = colorsOf('noel');
		expect(heroLook('noel').garland).toBe('lights');
		for (const color of heroLook('noel').garlandColors) expect(lights.has(color)).toBe(true);
		expect(heroLook('fete-nationale').garland).toBe('bunting');
		expect(heroLook('hiver').garland).toBeUndefined();
	});

	it('adds a sun in summer and a moon at halloween', () => {
		expect(colorsOf('ete').has('#ffd23f')).toBe(true);
		expect(colorsOf('halloween').has('#f0a040')).toBe(true);
	});

	it('keeps the sun and moon in the top corner on narrow layouts', () => {
		for (const [name, color] of [['ete', '#ffd23f'], ['halloween', '#f0a040']] as const) {
			const decor = buildDecor(name, 49, 106);
			const index = decor.palette.indexOf(color);
			let leftmost = Infinity;
			let lowest = 0;
			decor.cells.forEach((cell, i) => {
				if (cell !== index || i >= 49 * 40) return;
				leftmost = Math.min(leftmost, i % 49);
				lowest = Math.max(lowest, Math.floor(i / 49));
			});
			expect(leftmost).toBeGreaterThanOrEqual(49 - 12);
			expect(lowest).toBeLessThanOrEqual(14);
		}
	});

	it('works on a narrow tall layout', () => {
		const decor = buildDecor('hiver', 49, 106);
		expect(decor.cells.length).toBe(49 * 106);
		expect(decor.trees.length).toBeGreaterThan(0);
	});
});

describe('halloween decor', () => {
	it('sets pumpkins on the sand and flies visible bats', () => {
		expect(colorsOf('halloween').has('#f0801e')).toBe(true);
		expect(colorsOf('ete').has('#f0801e')).toBe(false);
		expect(heroLook('halloween').particle).toBe('bat');
		expect(heroLook('halloween').particleColors.map(luminance).every((value) => value >= 0.3)).toBe(
			true
		);
	});

	it('rests the pumpkins on the dune surface', () => {
		const decor = buildDecor('halloween', 160, 90);
		const index = decor.palette.indexOf('#f0801e');
		const bases = new Set<number>();
		decor.cells.forEach((cell, i) => {
			if (cell === index) bases.add(i % 160);
		});
		expect(bases.size).toBeGreaterThanOrEqual(6);
		decor.cells.forEach((cell, i) => {
			if (cell === index) expect(Math.floor(i / 160)).toBeLessThan(terrainTop(i % 160, 90));
		});
	});
});

describe('contrast', () => {
	it('keeps grains and rock bright enough against the dark backgrounds', () => {
		for (const name of THEME_NAMES) {
			const look = heroLook(name);
			for (const grain of look.grains) expect(luminance(grain)).toBeGreaterThanOrEqual(0.4);
			expect(luminance(look.rock)).toBeGreaterThanOrEqual(0.2);
		}
	});

	it('keeps the rock clearly darker than the grains', () => {
		for (const name of THEME_NAMES) {
			const look = heroLook(name);
			const mean = look.grains.map(luminance).reduce((sum, value) => sum + value, 0) / 4;
			expect(mean - luminance(look.rock)).toBeGreaterThanOrEqual(0.25);
		}
	});
});

describe('heroLook', () => {
	it('has four grain colors and capped particles for every theme', () => {
		for (const name of THEME_NAMES) {
			const look = heroLook(name);
			expect(look.grains.length).toBe(4);
			expect(look.density).toBeLessThanOrEqual(120);
			expect(look.particleColors.length).toBeGreaterThan(0);
		}
	});
});
