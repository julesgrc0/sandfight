export type PageSeo = {
	title: string;
	description: string;
	path: string;
	noindex: boolean;
};

export const SITE_NAME = 'Sand Fight';
export const OG_IMAGE_PATH = '/og.png';
export const OG_IMAGE_WIDTH = 1200;
export const OG_IMAGE_HEIGHT = 630;

const BACKSLASH = String.fromCharCode(92);

const DESCRIPTION =
	'Artillerie sur terrain de sable destructible, de 2 à 4 joueurs, en ligne ou contre des bots. Jouable dans le navigateur, sur Windows, macOS, Linux, Android et iOS.';

export const pages: Record<string, PageSeo> = {
	'/': {
		title: 'Sand Fight - Artillerie sur sable destructible',
		description: DESCRIPTION,
		path: '/',
		noindex: false
	},
	'/credits': {
		title: 'Crédits - Sand Fight',
		description: 'Les ressources open source utilisées par Sand Fight : police, icônes, moteur et bibliothèques.',
		path: '/credits',
		noindex: false
	},
	'/play': {
		title: 'Jouer - Sand Fight',
		description: DESCRIPTION,
		path: '/play',
		noindex: true
	}
};

export const seoFor = (routeId: string | null): PageSeo => pages[routeId ?? '/'] ?? pages['/'];

export const absoluteUrl = (site: string, path: string): string => {
	const root = site.replace(/\/+$/, '');
	return path === '/' ? root + '/' : root + path;
};

export const gameJsonLd = (site: string): Record<string, unknown> => ({
	'@context': 'https://schema.org',
	'@type': 'VideoGame',
	name: SITE_NAME,
	description: DESCRIPTION,
	url: absoluteUrl(site, '/'),
	image: absoluteUrl(site, OG_IMAGE_PATH),
	inLanguage: 'fr',
	genre: ['Artillerie', 'Stratégie', 'Multijoueur'],
	gamePlatform: ['Web browser', 'Windows', 'macOS', 'Linux', 'Android', 'iOS'],
	operatingSystem: 'Windows, macOS, Linux, Android, iOS, Web browser',
	applicationCategory: 'Game',
	playMode: 'MultiPlayer',
	numberOfPlayers: { '@type': 'QuantitativeValue', minValue: 2, maxValue: 4 },
	offers: { '@type': 'Offer', price: '0', priceCurrency: 'EUR', availability: 'https://schema.org/InStock' }
});

export const jsonLdScript = (data: Record<string, unknown>): string =>
	'<script type="application/ld+json">' +
	JSON.stringify(data).replace(/</g, BACKSLASH + 'u003c') +
	'</script>';

export const sitemapXml = (site: string): string =>
	'<?xml version="1.0" encoding="UTF-8"?>\n' +
	'<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n' +
	Object.values(pages)
		.filter((page) => !page.noindex)
		.map((page) => `\t<url><loc>${absoluteUrl(site, page.path)}</loc></url>\n`)
		.join('') +
	'</urlset>\n';

export const robotsTxt = (site: string): string =>
	`User-agent: *\nDisallow:\n\nSitemap: ${absoluteUrl(site, '/sitemap.xml')}\n`;
