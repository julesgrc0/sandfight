export const LANGS = ['en', 'zh', 'hi', 'es', 'ar', 'fr', 'bn', 'pt', 'ru', 'id'] as const;

export type Lang = (typeof LANGS)[number];

export const SOURCE_LANG: Lang = 'fr';
export const STORAGE_KEY = 'sandfight-language';
export const LOCALIZED_ROUTE = '/[[lang=lang]]';
export const PAGE_PATHS = ['/', '/credits', '/play'] as const;

export const NATIVE_NAMES: Record<Lang, string> = {
	en: 'English',
	zh: '中文',
	hi: 'हिन्दी',
	es: 'Español',
	ar: 'العربية',
	fr: 'Français',
	bn: 'বাংলা',
	pt: 'Português',
	ru: 'Русский',
	id: 'Bahasa Indonesia'
};

export const HTML_TAGS: Record<Lang, string> = {
	en: 'en',
	zh: 'zh-Hans',
	hi: 'hi',
	es: 'es',
	ar: 'ar',
	fr: 'fr',
	bn: 'bn',
	pt: 'pt-BR',
	ru: 'ru',
	id: 'id'
};

export const OG_LOCALES: Record<Lang, string> = {
	en: 'en_US',
	zh: 'zh_CN',
	hi: 'hi_IN',
	es: 'es_ES',
	ar: 'ar_AR',
	fr: 'fr_FR',
	bn: 'bn_IN',
	pt: 'pt_BR',
	ru: 'ru_RU',
	id: 'id_ID'
};

export const dirOf = (lang: Lang): 'ltr' | 'rtl' => (lang === 'ar' ? 'rtl' : 'ltr');

export const isLang = (value: unknown): value is Lang => LANGS.some((lang) => lang === value);

export const fromTag = (tag: string): Lang | undefined => {
	const primary = tag.split(/[-_.@]/)[0].toLowerCase();
	const code = primary === 'in' ? 'id' : primary;
	return isLang(code) ? code : undefined;
};

export const detectLanguage = (tags: readonly string[]): Lang =>
	tags.map(fromTag).find((lang) => lang !== undefined) ?? 'en';

export const langOfParam = (param: string | undefined): Lang =>
	isLang(param) ? param : SOURCE_LANG;

export const paramOf = (lang: Lang): Lang | undefined =>
	lang === SOURCE_LANG ? undefined : lang;

export const localizedPath = (path: string, lang: Lang): string => {
	if (lang === SOURCE_LANG) return path;
	return path === '/' ? `/${lang}` : `/${lang}${path}`;
};

export const pageOfRoute = (routeId: string | null): string | null =>
	routeId === null ? null : routeId.replace(LOCALIZED_ROUTE, '') || '/';

export const isCrawler = (userAgent: string): boolean =>
	/(?<!cu)bot(?![a-z])|crawl|spider|slurp|facebookexternalhit|preview|lighthouse/i.test(userAgent);

export const redirectTarget = (
	address: { pathname: string; search: string; hash: string },
	base: string,
	stored: string | null,
	tags: readonly string[]
): string | null => {
	const path = address.pathname.slice(base.length).replace(/(\/index)?\.html$|(?<=.)\/$/, '') || '/';
	if (!PAGE_PATHS.some((page) => page === path)) return null;
	const lang = isLang(stored) ? stored : detectLanguage(tags);
	if (lang === SOURCE_LANG) return null;
	return base + localizedPath(path, lang) + address.search + address.hash;
};
