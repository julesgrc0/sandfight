import { describe, expect, it } from 'vitest';
import { absoluteUrl, gameJsonLd, jsonLdScript, robotsTxt, seoFor, sitemapXml } from './seo';

const site = 'https://julesgrc0.github.io/sandfight/';

describe('absoluteUrl', () => {
	it('keeps the base path and avoids double slashes', () => {
		expect(absoluteUrl(site, '/')).toBe('https://julesgrc0.github.io/sandfight/');
		expect(absoluteUrl(site, '/play')).toBe('https://julesgrc0.github.io/sandfight/play');
	});
});

describe('seoFor', () => {
	it('falls back to the home page', () => {
		expect(seoFor(null).path).toBe('/');
		expect(seoFor('/unknown').path).toBe('/');
	});

	it('indexes the credits page', () => {
		expect(seoFor('/credits').path).toBe('/credits');
		expect(seoFor('/credits').noindex).toBe(false);
		expect(sitemapXml(site)).toContain('<loc>https://julesgrc0.github.io/sandfight/credits</loc>');
	});

	it('marks the play page noindex', () => {
		expect(seoFor('/play').noindex).toBe(true);
		expect(seoFor('/').noindex).toBe(false);
	});
});

describe('gameJsonLd', () => {
	it('describes a free French video game', () => {
		const data = gameJsonLd(site) as Record<string, any>;
		expect(data['@type']).toBe('VideoGame');
		expect(data.applicationCategory).toBe('Game');
		expect(data.inLanguage).toBe('fr');
		expect(data.offers.price).toBe('0');
		expect(data.url).toBe('https://julesgrc0.github.io/sandfight/');
	});

	it('names the phones among the platforms', () => {
		const data = gameJsonLd(site) as Record<string, any>;
		expect(data.gamePlatform).toContain('Android');
		expect(data.gamePlatform).toContain('iOS');
		expect(data.operatingSystem).toContain('Android, iOS');
		expect(seoFor('/').description).toContain('Android');
	});

	it('announces 2 to 8 players', () => {
		const data = gameJsonLd(site) as Record<string, any>;
		expect(data.numberOfPlayers.minValue).toBe(2);
		expect(data.numberOfPlayers.maxValue).toBe(8);
		expect(data.description).toContain('2 à 8 joueurs');
	});

	it('cannot close its script tag', () => {
		const script = jsonLdScript({ name: '</script><b>' });
		expect(script.slice(1, -9)).not.toContain('</script');
		expect(script.endsWith('</script>')).toBe(true);
	});
});

describe('sitemap and robots', () => {
	it('lists only indexable pages', () => {
		const xml = sitemapXml(site);
		expect(xml).toContain('<loc>https://julesgrc0.github.io/sandfight/</loc>');
		expect(xml).not.toContain('/play');
	});

	it('points robots.txt to the sitemap', () => {
		expect(robotsTxt(site)).toContain('Sitemap: https://julesgrc0.github.io/sandfight/sitemap.xml');
	});
});
