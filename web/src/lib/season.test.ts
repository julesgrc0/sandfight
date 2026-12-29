import { describe, expect, it } from 'vitest';
import {
	THEME_NAMES,
	civilFromDate,
	currentTheme,
	daisyThemeName,
	daysFromCivil,
	isHoliday,
	easterSunday,
	seasonOf,
	themeFromName,
	themeFromQuery,
	themeOf,
	type CivilDate,
	type ThemeName
} from './season';
import { fr } from './i18n/messages/fr';

const date = (year: number, month: number, day: number): CivilDate => ({ year, month, day });

describe('easterSunday', () => {
	it('matches known years', () => {
		for (const [year, month, day] of [
			[2000, 4, 23],
			[2024, 3, 31],
			[2025, 4, 20],
			[2026, 4, 5],
			[2027, 3, 28],
			[2038, 4, 25]
		]) {
			expect(easterSunday(year)).toEqual(date(year, month, day));
		}
	});
});

describe('daysFromCivil', () => {
	it('counts days since 1970', () => {
		expect(daysFromCivil(date(1970, 1, 1))).toBe(0);
		expect(daysFromCivil(date(2000, 3, 1))).toBe(11_017);
	});
});

describe('seasonOf', () => {
	it('follows the meteorological months', () => {
		const cases: [CivilDate, string][] = [
			[date(2027, 3, 1), 'printemps'],
			[date(2027, 5, 31), 'printemps'],
			[date(2027, 6, 1), 'ete'],
			[date(2027, 8, 31), 'ete'],
			[date(2027, 9, 1), 'automne'],
			[date(2027, 11, 30), 'automne'],
			[date(2027, 12, 1), 'hiver'],
			[date(2028, 2, 29), 'hiver'],
			[date(2028, 3, 1), 'printemps']
		];
		for (const [day, expected] of cases) expect(seasonOf(day)).toBe(expected);
	});
});

describe('themeOf', () => {
	it('keeps holiday windows inclusive and gives them priority', () => {
		const cases: [CivilDate, ThemeName][] = [
			[date(2027, 12, 14), 'hiver'],
			[date(2027, 12, 15), 'noel'],
			[date(2027, 12, 26), 'noel'],
			[date(2027, 12, 27), 'hiver'],
			[date(2027, 12, 29), 'hiver'],
			[date(2027, 12, 30), 'nouvel-an'],
			[date(2027, 12, 31), 'nouvel-an'],
			[date(2028, 1, 1), 'nouvel-an'],
			[date(2028, 1, 2), 'nouvel-an'],
			[date(2028, 1, 3), 'hiver'],
			[date(2027, 10, 24), 'automne'],
			[date(2027, 10, 25), 'halloween'],
			[date(2027, 11, 1), 'halloween'],
			[date(2027, 11, 2), 'automne'],
			[date(2027, 7, 12), 'ete'],
			[date(2027, 7, 13), 'fete-nationale'],
			[date(2027, 7, 15), 'fete-nationale'],
			[date(2027, 7, 16), 'ete'],
			[date(2027, 2, 12), 'hiver'],
			[date(2027, 2, 13), 'saint-valentin'],
			[date(2027, 2, 15), 'saint-valentin'],
			[date(2027, 2, 16), 'hiver'],
			[date(2026, 4, 1), 'printemps'],
			[date(2026, 4, 2), 'paques'],
			[date(2026, 4, 6), 'paques'],
			[date(2026, 4, 7), 'printemps'],
			[date(2024, 3, 27), 'printemps'],
			[date(2024, 3, 28), 'paques'],
			[date(2024, 4, 1), 'paques'],
			[date(2024, 4, 2), 'printemps']
		];
		for (const [day, expected] of cases) expect(themeOf(day)).toBe(expected);
	});

	it('is noel on 2026-12-16', () => {
		expect(themeOf(date(2026, 12, 16))).toBe('noel');
	});
});

describe('theme names', () => {
	it('round trip and ignore case', () => {
		for (const name of THEME_NAMES) {
			expect(themeFromName(name)).toBe(name);
			expect(themeFromName(name.toUpperCase())).toBe(name);
		}
		expect(themeFromName('xyz')).toBeUndefined();
		expect(themeFromName('')).toBeUndefined();
	});

	it('parses the theme query parameter', () => {
		expect(themeFromQuery('?theme=halloween')).toBe('halloween');
		expect(themeFromQuery('?signal=x&theme=paques')).toBe('paques');
		expect(themeFromQuery('?theme=')).toBeUndefined();
		expect(themeFromQuery('')).toBeUndefined();
	});

	it('lets the query override the calendar and reads the date in UTC', () => {
		const now = new Date(Date.UTC(2026, 11, 16, 23, 59));
		expect(civilFromDate(now)).toEqual(date(2026, 12, 16));
		expect(currentTheme('', now)).toBe('noel');
		expect(currentTheme('?theme=ete', now)).toBe('ete');
		expect(currentTheme('?theme=nope', now)).toBe('noel');
	});

	it('prefixes daisyui names and gives taglines to holidays only', () => {
		expect(daisyThemeName('noel')).toBe('sandfight-noel');
		expect(Object.keys(fr.taglines)).toEqual(THEME_NAMES.filter(isHoliday));
	});
});
