export type Season = 'printemps' | 'ete' | 'automne' | 'hiver';
export type Holiday =
	| 'noel'
	| 'nouvel-an'
	| 'halloween'
	| 'paques'
	| 'fete-nationale'
	| 'saint-valentin';
export type ThemeName = Season | Holiday;

export type CivilDate = { year: number; month: number; day: number };

export const THEME_NAMES: readonly ThemeName[] = [
	'printemps',
	'ete',
	'automne',
	'hiver',
	'noel',
	'nouvel-an',
	'halloween',
	'paques',
	'fete-nationale',
	'saint-valentin'
];

const HOLIDAYS: readonly string[] = [
	'noel',
	'nouvel-an',
	'halloween',
	'paques',
	'fete-nationale',
	'saint-valentin'
];

export const isHoliday = (name: ThemeName): name is Holiday => HOLIDAYS.includes(name);

const MS_PER_DAY = 86_400_000;

export const daysFromCivil = (date: CivilDate): number =>
	Date.UTC(date.year, date.month - 1, date.day) / MS_PER_DAY;

export function easterSunday(year: number): CivilDate {
	const a = year % 19;
	const b = Math.floor(year / 100);
	const c = year % 100;
	const d = Math.floor(b / 4);
	const e = b % 4;
	const f = Math.floor((b + 8) / 25);
	const g = Math.floor((b - f + 1) / 3);
	const h = (19 * a + b - d - g + 15) % 30;
	const i = Math.floor(c / 4);
	const k = c % 4;
	const l = (32 + 2 * e + 2 * i - h - k) % 7;
	const m = Math.floor((a + 11 * h + 22 * l) / 451);
	const month = Math.floor((h + l - 7 * m + 114) / 31);
	const day = ((h + l - 7 * m + 114) % 31) + 1;
	return { year, month, day };
}

export function seasonOf(date: CivilDate): Season {
	if (date.month >= 3 && date.month <= 5) return 'printemps';
	if (date.month >= 6 && date.month <= 8) return 'ete';
	if (date.month >= 9 && date.month <= 11) return 'automne';
	return 'hiver';
}

const between = (date: CivilDate, from: [number, number], to: [number, number]): boolean => {
	const key = date.month * 100 + date.day;
	return key >= from[0] * 100 + from[1] && key <= to[0] * 100 + to[1];
};

export function holidayOf(date: CivilDate): Holiday | undefined {
	const offset = daysFromCivil(date) - daysFromCivil(easterSunday(date.year));
	if (offset >= -3 && offset <= 1) return 'paques';
	if (between(date, [12, 15], [12, 26])) return 'noel';
	if (between(date, [12, 30], [12, 31]) || between(date, [1, 1], [1, 2])) return 'nouvel-an';
	if (between(date, [10, 25], [11, 1])) return 'halloween';
	if (between(date, [7, 13], [7, 15])) return 'fete-nationale';
	if (between(date, [2, 13], [2, 15])) return 'saint-valentin';
	return undefined;
}

export const themeOf = (date: CivilDate): ThemeName => holidayOf(date) ?? seasonOf(date);

export const themeFromName = (name: string): ThemeName | undefined =>
	THEME_NAMES.find((known) => known === name.toLowerCase());

export function themeFromQuery(query: string): ThemeName | undefined {
	for (const pair of query.replace(/^\?/, '').split('&')) {
		if (pair.startsWith('theme=')) return themeFromName(pair.slice('theme='.length));
	}
	return undefined;
}

export const civilFromDate = (now: Date): CivilDate => ({
	year: now.getUTCFullYear(),
	month: now.getUTCMonth() + 1,
	day: now.getUTCDate()
});

export const currentTheme = (query: string, now: Date): ThemeName =>
	themeFromQuery(query) ?? themeOf(civilFromDate(now));

export const naturalSeason = (name: ThemeName): Season => {
	switch (name) {
		case 'noel':
		case 'nouvel-an':
		case 'saint-valentin':
			return 'hiver';
		case 'paques':
			return 'printemps';
		case 'fete-nationale':
			return 'ete';
		case 'halloween':
			return 'automne';
		default:
			return name;
	}
};

export const THEME_ATTRIBUTE_PREFIX = 'sandfight-';

export const daisyThemeName = (name: ThemeName): string => THEME_ATTRIBUTE_PREFIX + name;

export const TAGLINES: Partial<Record<ThemeName, string>> = {
	noel: 'Joyeux Noël !',
	'nouvel-an': 'Bonne année !',
	halloween: 'Joyeux Halloween !',
	paques: 'Joyeuses Pâques !',
	'fete-nationale': 'Bonne fête nationale !',
	'saint-valentin': 'Joyeuse Saint-Valentin !'
};

export const taglineOf = (name: ThemeName): string => TAGLINES[name] ?? '';
