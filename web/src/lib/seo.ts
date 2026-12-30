import {
	HTML_TAGS,
	LANGS,
	PAGE_PATHS,
	SOURCE_LANG,
	localizedPath,
	type Lang
} from './i18n/lang.ts';
import type { Messages } from './i18n/messages/fr.ts';

export type PageSeo = {
	title: string;
	description: string;
	path: string;
	noindex: boolean;
};

export type Alternate = { hreflang: string; href: string };

export const SITE_NAME = 'Sand Fight';
export const OG_IMAGE_PATH = '/og.png';
export const OG_IMAGE_WIDTH = 1200;
export const OG_IMAGE_HEIGHT = 630;

const BACKSLASH = String.fromCharCode(92);

type PagePath = (typeof PAGE_PATHS)[number];

const UNINDEXED: readonly PagePath[] = ['/play'];

const texts: Record<PagePath, (t: Messages) => { title: string; description: string }> = {
	'/': (t) => ({ title: t.seo.homeTitle, description: t.seo.description }),
	'/credits': (t) => ({ title: t.seo.creditsTitle, description: t.seo.creditsDescription }),
	'/play': (t) => ({ title: t.seo.playTitle, description: t.seo.description })
};

export const seoFor = (page: string | null, lang: Lang, t: Messages): PageSeo => {
	const path = PAGE_PATHS.find((known) => known === page) ?? '/';
	return {
		...texts[path](t),
		path: localizedPath(path, lang),
		noindex: UNINDEXED.includes(path)
	};
};

export const absoluteUrl = (site: string, path: string): string => {
	const root = site.replace(/\/+$/, '');
	return path === '/' ? root + '/' : root + path;
};

export const alternatesFor = (site: string, page: string): Alternate[] => [
	...LANGS.map((lang) => ({
		hreflang: HTML_TAGS[lang],
		href: absoluteUrl(site, localizedPath(page, lang))
	})),
	{ hreflang: 'x-default', href: absoluteUrl(site, localizedPath(page, SOURCE_LANG)) }
];

export const gameJsonLd = (site: string, lang: Lang, t: Messages): Record<string, unknown> => ({
	'@context': 'https://schema.org',
	'@type': 'VideoGame',
	name: SITE_NAME,
	description: t.seo.description,
	url: absoluteUrl(site, localizedPath('/', lang)),
	image: absoluteUrl(site, OG_IMAGE_PATH),
	inLanguage: HTML_TAGS[lang],
	genre: [t.seo.genreArtillery, t.seo.genreStrategy, t.seo.genreMultiplayer],
	gamePlatform: ['Web browser', 'Windows', 'macOS', 'Linux', 'Android', 'iOS'],
	operatingSystem: 'Windows, macOS, Linux, Android, iOS, Web browser',
	applicationCategory: 'Game',
	playMode: 'MultiPlayer',
	numberOfPlayers: { '@type': 'QuantitativeValue', minValue: 2, maxValue: 8 },
	offers: { '@type': 'Offer', price: '0', priceCurrency: 'EUR', availability: 'https://schema.org/InStock' }
});

export const jsonLdScript = (data: Record<string, unknown>): string =>
	'<script type="application/ld+json">' +
	JSON.stringify(data).replace(/</g, BACKSLASH + 'u003c') +
	'</script>';

const sitemapEntry = (site: string, page: string, lang: Lang): string =>
	`\t<url>\n\t\t<loc>${absoluteUrl(site, localizedPath(page, lang))}</loc>\n` +
	alternatesFor(site, page)
		.map(
			({ hreflang, href }) =>
				`\t\t<xhtml:link rel="alternate" hreflang="${hreflang}" href="${href}"/>\n`
		)
		.join('') +
	'\t</url>\n';

export const sitemapXml = (site: string): string =>
	'<?xml version="1.0" encoding="UTF-8"?>\n' +
	'<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n' +
	PAGE_PATHS.filter((page) => !UNINDEXED.includes(page))
		.flatMap((page) => LANGS.map((lang) => sitemapEntry(site, page, lang)))
		.join('') +
	'</urlset>\n';

export const robotsTxt = (site: string): string =>
	`User-agent: *\nDisallow:\n\nSitemap: ${absoluteUrl(site, '/sitemap.xml')}\n`;
