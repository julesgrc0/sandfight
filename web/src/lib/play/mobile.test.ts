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
	class FakeTouchEvent {
		isTrusted = false;
		cancelable = true;
		touches: number[];
		changedTouches: number[];
		constructor(
			public type: string,
			init: { touches: number[]; changedTouches: number[] }
		) {
			this.touches = init.touches;
			this.changedTouches = init.changedTouches;
		}
		stopImmediatePropagation = vi.fn();
		preventDefault = vi.fn();
	}

	function lift(type: string, touches: number[], changedTouches: number[], isTrusted = true) {
		vi.stubGlobal('TouchEvent', FakeTouchEvent);
		const listeners = new Map<string, (event: unknown) => void>();
		const sent: FakeTouchEvent[] = [];
		const canvas = {
			addEventListener: (name: string, listener: (event: unknown) => void) => {
				listeners.set(name, listener);
			},
			removeEventListener: (name: string) => {
				listeners.delete(name);
			},
			dispatchEvent: (event: FakeTouchEvent) => {
				sent.push(event);
				return true;
			}
		};
		const remove = splitLiftedTouches(canvas as unknown as HTMLElement);
		const event = new FakeTouchEvent(type, { touches, changedTouches });
		event.isTrusted = isTrusted;
		listeners.get(type)?.(event);
		remove();
		vi.unstubAllGlobals();
		return { event, listeners, steps: sent.map((step) => [step.type, step.changedTouches]) };
	}

	it('replaces a cancel or a grouped lift with one lift per finger', () => {
		for (const type of ['touchcancel', 'touchend']) {
			const { event, listeners, steps } = lift(type, [], [4, 5]);
			expect(steps).toEqual([
				['touchend', [4]],
				['touchend', [5]]
			]);
			expect(event.stopImmediatePropagation).toHaveBeenCalled();
			expect(listeners.size).toBe(0);
		}
	});

	it('keeps the original event when a synthetic touch is rejected', () => {
		const rejected = class {
			constructor() {
				throw new TypeError('Illegal constructor');
			}
		};
		const event = {
			type: 'touchcancel',
			isTrusted: true,
			cancelable: true,
			touches: [],
			changedTouches: [4, 5],
			stopImmediatePropagation: vi.fn(),
			preventDefault: vi.fn()
		};
		const listeners = new Map<string, (event: unknown) => void>();
		const canvas = {
			addEventListener: (name: string, listener: (event: unknown) => void) => {
				listeners.set(name, listener);
			},
			dispatchEvent: vi.fn()
		};
		vi.stubGlobal('TouchEvent', rejected);
		splitLiftedTouches(canvas as unknown as HTMLElement);
		expect(() => listeners.get('touchcancel')?.(event)).toThrow(TypeError);
		vi.unstubAllGlobals();
		expect(event.stopImmediatePropagation).not.toHaveBeenCalled();
		expect(event.preventDefault).not.toHaveBeenCalled();
		expect(canvas.dispatchEvent).not.toHaveBeenCalled();
	});

	it('leaves a single lift and synthetic events alone', () => {
		expect(lift('touchend', [], [4]).steps).toEqual([]);
		expect(lift('touchend', [], [4, 5], false).steps).toEqual([]);
		expect(lift('touchcancel', [], [4]).steps).toEqual([['touchend', [4]]]);
	});
});
