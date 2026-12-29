import { describe, expect, it } from 'vitest';
import {
	LANGS,
	NATIVE_NAMES,
	detectLanguage,
	dirOf,
	fromTag,
	isCrawler,
	localizedPath,
	pageOfRoute,
	redirectTarget
} from './lang';
import { loadMessages } from './index';

const at = (pathname: string, search = '', hash = '') => ({ pathname, search, hash });

const shape = (value: unknown, path = ''): string[] => {
	if (typeof value === 'string') return value.trim() ? [path + ':string'] : [path + ':empty'];
	if (typeof value === 'function') return [path + ':function/' + value.length];
	return Object.entries(value as object).flatMap(([key, child]) => shape(child, path + '.' + key));
};

describe('detectLanguage', () => {
	it('reads the region, script and encoding tags of the system', () => {
		expect(fromTag('pt_PT.UTF-8')).toBe('pt');
		expect(fromTag('zh-Hans-CN')).toBe('zh');
		expect(fromTag('es-419')).toBe('es');
		expect(fromTag('in-ID')).toBe('id');
		expect(fromTag('in')).toBe('id');
		expect(fromTag('C')).toBeUndefined();
		expect(fromTag('')).toBeUndefined();
	});

	it('takes the first known tag and falls back to English', () => {
		expect(detectLanguage(['de-DE', 'ru-RU'])).toBe('ru');
		expect(detectLanguage(['de-DE'])).toBe('en');
		expect(detectLanguage([])).toBe('en');
	});

	it('lists the ten languages in order', () => {
		expect(LANGS).toEqual(['en', 'zh', 'hi', 'es', 'ar', 'fr', 'bn', 'pt', 'ru', 'id']);
		expect(NATIVE_NAMES.id).toBe('Bahasa Indonesia');
		expect(LANGS.filter((lang) => dirOf(lang) === 'rtl')).toEqual(['ar']);
	});
});

describe('addresses', () => {
	it('keeps French unprefixed', () => {
		expect(localizedPath('/', 'fr')).toBe('/');
		expect(localizedPath('/play', 'fr')).toBe('/play');
		expect(localizedPath('/', 'en')).toBe('/en');
		expect(localizedPath('/credits', 'ar')).toBe('/ar/credits');
	});

	it('drops the language segment from route ids', () => {
		expect(pageOfRoute('/[[lang=lang]]')).toBe('/');
		expect(pageOfRoute('/[[lang=lang]]/play')).toBe('/play');
		expect(pageOfRoute(null)).toBeNull();
	});
});

describe('redirectTarget', () => {
	it('keeps the room link when it changes language', () => {
		expect(redirectTarget(at('/', '', '#join=K7Q2PX'), '', null, ['en-US'])).toBe('/en#join=K7Q2PX');
		expect(redirectTarget(at('/play', '?theme=ete', '#join=K7Q2PX'), '', null, ['ru'])).toBe(
			'/ru/play?theme=ete#join=K7Q2PX'
		);
		expect(redirectTarget(at('/sandfight/play', '', '#join=K7Q2PX'), '/sandfight', null, ['zh-CN'])).toBe(
			'/sandfight/zh/play#join=K7Q2PX'
		);
	});

	it('handles the base path, slashes and file names', () => {
		expect(redirectTarget(at('/sandfight/'), '/sandfight', null, ['es'])).toBe('/sandfight/es');
		expect(redirectTarget(at('/sandfight'), '/sandfight', null, ['es'])).toBe('/sandfight/es');
		expect(redirectTarget(at('/index.html'), '', null, ['es'])).toBe('/es');
		expect(redirectTarget(at('/credits.html'), '', null, ['es'])).toBe('/es/credits');
	});

	it('never moves an address that names a language', () => {
		expect(redirectTarget(at('/en'), '', 'ru', ['ar'])).toBeNull();
		expect(redirectTarget(at('/sandfight/ar/play'), '/sandfight', null, ['en'])).toBeNull();
		expect(redirectTarget(at('/sh'), '', null, ['en'])).toBeNull();
	});

	it('follows the saved choice before the browser', () => {
		expect(redirectTarget(at('/'), '', 'fr', ['en'])).toBeNull();
		expect(redirectTarget(at('/'), '', 'bn', ['fr'])).toBe('/bn');
		expect(redirectTarget(at('/'), '', 'auto', ['pt-BR'])).toBe('/pt');
		expect(redirectTarget(at('/'), '', 'xx', ['fr-CA'])).toBeNull();
	});
});

describe('isCrawler', () => {
	it('recognises indexing robots and previewers', () => {
		expect(isCrawler('Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)')).toBe(true);
		expect(isCrawler('Mozilla/5.0 (compatible; bingbot/2.0; +http://www.bing.com/bingbot.htm)')).toBe(true);
		expect(isCrawler('facebookexternalhit/1.1 (+http://www.facebook.com/externalhit_uatext.php)')).toBe(true);
	});

	it('leaves the Cubot phones of players alone', () => {
		expect(
			isCrawler(
				'Mozilla/5.0 (Linux; Android 11; CUBOT X50) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Mobile Safari/537.36'
			)
		).toBe(false);
	});

	it('leaves the browsers of players alone', () => {
		expect(
			isCrawler(
				'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36'
			)
		).toBe(false);
		expect(
			isCrawler(
				'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1'
			)
		).toBe(false);
		expect(isCrawler('Mozilla/5.0 (X11; Linux x86_64; rv:143.0) Gecko/20100101 Firefox/143.0')).toBe(false);
	});
});

describe('messages', () => {
	it('gives every language the same non empty keys as French', async () => {
		const french = shape(await loadMessages('fr')).sort();
		expect(french.length).toBeGreaterThan(100);
		for (const lang of LANGS) {
			const found = shape(await loadMessages(lang)).sort();
			expect(found, lang).toEqual(french);
		}
	});
});
