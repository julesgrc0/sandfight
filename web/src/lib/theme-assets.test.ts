import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { THEME_NAMES, daisyThemeName, themeOf, type ThemeName } from './season';

const webRoot = resolve(import.meta.dirname, '..', '..');
const css = readFileSync(join(webRoot, 'src', 'app.css'), 'utf8');
const html = readFileSync(join(webRoot, 'src', 'app.html'), 'utf8');

const luminance = (hex: string): number => {
	const channels = [1, 3, 5].map((offset) => {
		const value = parseInt(hex.slice(offset, offset + 2), 16) / 255;
		return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
	});
	return 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
};

const contrast = (first: string, second: string): number => {
	const [high, low] = [luminance(first), luminance(second)].sort((a, b) => b - a);
	return (high + 0.05) / (low + 0.05);
};

const blockOf = (name: string): Record<string, string> => {
	const start = css.indexOf(`name: '${name}'`);
	expect(start).toBeGreaterThan(-1);
	const end = css.indexOf('}', start);
	const variables: Record<string, string> = {};
	for (const match of css.slice(start, end).matchAll(/--([a-z0-9-]+):\s*([^;]+);/g)) {
		variables[match[1]] = match[2].trim();
	}
	return variables;
};

describe('daisyui themes', () => {
	it('defines one readable square theme per season and holiday', () => {
		for (const name of THEME_NAMES) {
			const theme = blockOf(daisyThemeName(name));
			expect(contrast(theme['color-base-content'], theme['color-base-100'])).toBeGreaterThanOrEqual(4.5);
			for (const role of ['primary', 'secondary', 'accent']) {
				expect(contrast(theme[`color-${role}-content`], theme[`color-${role}`])).toBeGreaterThanOrEqual(4.5);
			}
			expect(theme['radius-box']).toBe('0');
			expect(theme['border']).toBe('2px');
			expect(theme['depth']).toBe('0');
		}
	});
});

describe('event line', () => {
	it('is readable on base-100 for every theme', () => {
		for (const name of THEME_NAMES) {
			const theme = blockOf(daisyThemeName(name));
			expect(contrast(theme['color-primary'], theme['color-base-100'])).toBeGreaterThanOrEqual(4.5);
		}
	});
});

const runInlineScript = (search: string, now: Date): string => {
	const source = /<script>([\s\S]*?)<\/script>/.exec(html)?.[1] ?? '';
	let applied = '';
	const documentStub = {
		documentElement: {
			setAttribute: (_name: string, value: string) => {
				applied = value;
			}
		}
	};
	class FixedDate extends Date {
		constructor() {
			super(now.getTime());
		}
	}
	new Function('location', 'document', 'Date', source)({ search }, documentStub, FixedDate);
	return applied;
};

describe('inline theme script', () => {
	it('follows the calendar rules of season.ts on every day of several years', () => {
		for (const year of [2024, 2026, 2027, 2028]) {
			for (let day = 0; day < 366; day++) {
				const now = new Date(Date.UTC(year, 0, 1 + day, 12));
				if (now.getUTCFullYear() !== year) continue;
				const expected = themeOf({
					year,
					month: now.getUTCMonth() + 1,
					day: now.getUTCDate()
				});
				expect(runInlineScript('', now)).toBe(daisyThemeName(expected));
			}
		}
	});

	it('forces the theme from the query', () => {
		const now = new Date(Date.UTC(2027, 6, 1));
		const forced: ThemeName = 'halloween';
		expect(runInlineScript('?theme=halloween', now)).toBe(daisyThemeName(forced));
		expect(runInlineScript('?theme=nope', now)).toBe('sandfight-ete');
	});
});
