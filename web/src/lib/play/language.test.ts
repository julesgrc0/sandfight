import { afterEach, describe, expect, it, vi } from 'vitest';
import {
	createLanguageLoader,
	gameChoice,
	pageLanguage,
	withinPatience,
	type Arrival
} from './language.ts';

describe('gameChoice', () => {
	it('reads the language of the game settings', () => {
		expect(gameChoice('{"language":"ru"}')).toBe('ru');
		expect(gameChoice('{"version":1}')).toBe('auto');
		expect(gameChoice('{')).toBe('auto');
		expect(gameChoice('null')).toBe('auto');
		expect(gameChoice(null)).toBe('auto');
	});
});

describe('pageLanguage', () => {
	it('follows the site choice, then the address, then the browser', () => {
		expect(pageLanguage('es', 'ru', ['pt-BR'])).toBe('es');
		expect(pageLanguage('auto', 'ru', ['pt-BR'])).toBe('ru');
		expect(pageLanguage(null, 'fr', ['pt-BR'])).toBe('pt');
		expect(pageLanguage(null, 'fr', ['fr-CA'])).toBe('fr');
	});

	it('gives english for a language the game cannot draw', () => {
		expect(pageLanguage('zh', 'fr', ['fr-FR'])).toBe('en');
		expect(pageLanguage(null, 'ar', ['fr-FR'])).toBe('en');
		expect(pageLanguage(null, 'fr', ['hi-IN', 'fr'])).toBe('en');
		expect(pageLanguage(null, 'fr', ['de'])).toBe('en');
	});
});

describe('createLanguageLoader', () => {
	const setup = (read: (code: string) => Promise<string>) => {
		const posted: (Arrival | undefined)[] = [];
		const load = createLanguageLoader({
			system: () => 'ru',
			read,
			post: (arrival) => posted.push(arrival)
		});
		return { posted, load };
	};

	it('posts the chosen file, or the page language on auto', async () => {
		const { posted, load } = setup(async (code) => `file ${code}`);
		await load('es');
		expect(posted.at(-1)).toEqual({ code: 'es', system: 'ru', text: 'file es' });
		await load('auto');
		expect(posted.at(-1)).toEqual({ code: 'ru', system: 'ru', text: 'file ru' });
		await load('zh');
		expect(posted.at(-1)?.code).toBe('ru');
	});

	it('reads no file for french', async () => {
		const read = vi.fn(async () => 'x');
		const { posted, load } = setup(read);
		await load('fr');
		expect(read).not.toHaveBeenCalled();
		expect(posted.at(-1)).toEqual({ code: 'fr', system: 'ru', text: '' });
	});

	it('posts an empty text when the file cannot be read', async () => {
		const { posted, load } = setup(async () => {
			throw new Error('offline');
		});
		await load('es');
		expect(posted.at(-1)).toEqual({ code: 'es', system: 'ru', text: '' });
	});

	it('drops the answer of an older request', async () => {
		let release: (text: string) => void = () => {};
		const { posted, load } = setup((code) =>
			code === 'es'
				? new Promise<string>((resolve) => {
						release = resolve;
					})
				: Promise.resolve(code)
		);
		const slow = load('es');
		await load('pt');
		release('late');
		await slow;
		expect(posted.filter(Boolean).map((arrival) => arrival?.code)).toEqual(['pt']);
	});
});

describe('withinPatience', () => {
	afterEach(() => vi.useRealTimers());

	it('gives up on a slow file after the delay', async () => {
		vi.useFakeTimers();
		let done = false;
		void withinPatience(new Promise(() => {}), 3000).then(() => {
			done = true;
		});
		await vi.advanceTimersByTimeAsync(2999);
		expect(done).toBe(false);
		await vi.advanceTimersByTimeAsync(1);
		expect(done).toBe(true);
	});
});
