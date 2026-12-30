import { SOURCE_LANG, detectLanguage, isLang, type Lang } from '#lib/i18n/lang.ts';

export const DRAWABLE_LANGS: readonly Lang[] = ['en', 'es', 'fr', 'pt', 'ru', 'id'];
export const GAME_SETTINGS_KEY = 'sandfight.settings';
export const LANGUAGE_PATIENCE_MS = 3000;

export type Arrival = { code: Lang; system: Lang; text: string };

export const isDrawable = (value: unknown): value is Lang =>
	DRAWABLE_LANGS.some((lang) => lang === value);

export const gameChoice = (settings: string | null): string => {
	try {
		const parsed = JSON.parse(settings ?? '') as { language?: unknown } | null;
		return typeof parsed?.language === 'string' ? parsed.language : 'auto';
	} catch {
		return 'auto';
	}
};

export const pageLanguage = (
	stored: string | null,
	address: Lang,
	tags: readonly string[]
): Lang => {
	const inferred = address === SOURCE_LANG ? detectLanguage(tags) : address;
	const named = isLang(stored) ? stored : inferred;
	return isDrawable(named) ? named : 'en';
};

export const readLanguageFile = async (url: string): Promise<string> => {
	const response = await fetch(url);
	if (!response.ok) throw new Error(`${url}: ${response.status}`);
	return response.text();
};

export const createLanguageLoader = ({
	system,
	read,
	post
}: {
	system: () => Lang;
	read: (code: Lang) => Promise<string>;
	post: (arrival: Arrival | undefined) => void;
}) => {
	let latest = 0;
	return async (choice: string): Promise<void> => {
		const ticket = ++latest;
		post(undefined);
		const fallback = system();
		const code = isDrawable(choice) ? choice : fallback;
		const text = code === SOURCE_LANG ? '' : await read(code).catch(() => '');
		if (ticket === latest) post({ code, system: fallback, text });
	};
};

export const withinPatience = (task: Promise<unknown>, delay: number): Promise<unknown> =>
	Promise.race([task, new Promise((resolve) => setTimeout(resolve, delay))]);
