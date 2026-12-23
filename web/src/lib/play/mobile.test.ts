import { describe, expect, it, vi } from 'vitest';
import {
	GAME_VIEWPORT,
	PORTRAIT_QUERY,
	enterFullscreen,
	lockViewport,
	liftedOneByOne,
	splitLiftedTouches
} from './mobile';

describe('PORTRAIT_QUERY', () => {
	it('only matches touch screens clearly taller than wide', () => {
		expect(PORTRAIT_QUERY).toBe('(max-aspect-ratio: 4/5) and (pointer: coarse)');
	});
});

describe('lockViewport', () => {
	it('forbids zooming and restores the previous content', () => {
		const meta = { content: 'width=device-width, initial-scale=1' };
		const restore = lockViewport(meta);
		expect(meta.content).toBe(GAME_VIEWPORT);
		expect(meta.content).toContain('user-scalable=no');
		expect(meta.content).toContain('maximum-scale=1');
		restore();
		expect(meta.content).toBe('width=device-width, initial-scale=1');
	});
});

describe('enterFullscreen', () => {
	it('requests fullscreen when the API exists', () => {
		const requestFullscreen = vi.fn(() => Promise.resolve());
		expect(enterFullscreen({ requestFullscreen })).toBe(true);
		expect(requestFullscreen).toHaveBeenCalledOnce();
	});

	it('does nothing when the API is missing', () => {
		expect(enterFullscreen({})).toBe(false);
	});

	it('runs the follow-up once fullscreen is granted, never after a refusal', async () => {
		const granted = vi.fn();
		const refused = vi.fn();
		enterFullscreen({ requestFullscreen: () => Promise.resolve() }, granted);
		enterFullscreen({ requestFullscreen: () => Promise.reject(new Error('refused')) }, refused);
		await new Promise((done) => setTimeout(done));
		expect(granted).toHaveBeenCalledOnce();
		expect(refused).not.toHaveBeenCalled();
	});

	it('ignores a refused request', async () => {
		const requestFullscreen = vi.fn(() => Promise.reject(new Error('refused')));
		expect(enterFullscreen({ requestFullscreen })).toBe(true);
		await Promise.resolve();
		expect(requestFullscreen).toHaveBeenCalledOnce();
	});
});

describe('liftedOneByOne', () => {
	it('lifts one finger per step and keeps the others down', () => {
		expect(liftedOneByOne([1], [2, 3])).toEqual([
			{ touches: [1, 3], changed: [2] },
			{ touches: [1], changed: [3] }
		]);
	});
});

describe('splitLiftedTouches', () => {
	class WebKitTouchEvent extends Event {
		constructor(type: string, init: Record<string, unknown> = {}) {
			for (const name of ['touches', 'targetTouches', 'changedTouches']) {
				if (Array.isArray(init[name])) throw new TypeError('Type error');
			}
			super(type, init);
		}
	}

	type Lifted = Event & Record<string, unknown>;

	function lift(type: string, touches: number[], changedTouches: number[], isTrusted = true) {
		vi.stubGlobal('TouchEvent', WebKitTouchEvent);
		const listeners = new Map<string, (event: unknown) => void>();
		const sent: Lifted[] = [];
		const canvas = {
			addEventListener: (name: string, listener: (event: unknown) => void) => {
				listeners.set(name, listener);
			},
			removeEventListener: (name: string) => {
				listeners.delete(name);
			},
			dispatchEvent: (event: Lifted) => {
				sent.push(event);
				return true;
			}
		};
		const remove = splitLiftedTouches(canvas as unknown as HTMLElement);
		const event = {
			type,
			isTrusted,
			cancelable: true,
			ctrlKey: true,
			shiftKey: false,
			altKey: false,
			metaKey: false,
			touches,
			changedTouches,
			stopImmediatePropagation: vi.fn(),
			preventDefault: vi.fn()
		};
		listeners.get(type)?.(event);
		remove();
		vi.unstubAllGlobals();
		return { event, listeners, sent, steps: sent.map((step) => [step.type, step.changedTouches]) };
	}

	it('replaces a cancel or a grouped lift with one lift per finger', () => {
		for (const type of ['touchcancel', 'touchend']) {
			const { event, listeners, steps } = lift(type, [], [4, 5]);
			expect(steps).toEqual([
				['touchend', [4]],
				['touchend', [5]]
			]);
			expect(event.stopImmediatePropagation).toHaveBeenCalled();
			expect(event.preventDefault).toHaveBeenCalled();
			expect(listeners.size).toBe(0);
		}
	});

	it('sends everything the game reads without the WebKit constructor', () => {
		const [first] = lift('touchcancel', [1], [4, 5]).sent;
		expect(first).toMatchObject({
			bubbles: true,
			cancelable: true,
			isTrusted: false,
			touches: [1, 5],
			targetTouches: [1, 5],
			changedTouches: [4],
			ctrlKey: true,
			shiftKey: false,
			altKey: false,
			metaKey: false
		});
	});

	it('leaves a single lift and synthetic events alone', () => {
		expect(lift('touchend', [], [4]).steps).toEqual([]);
		expect(lift('touchend', [], [4, 5], false).steps).toEqual([]);
		expect(lift('touchcancel', [], [4]).steps).toEqual([['touchend', [4]]]);
	});
});
