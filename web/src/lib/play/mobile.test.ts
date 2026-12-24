import { describe, expect, it, vi } from 'vitest';
import {
	GAME_VIEWPORT,
	PORTRAIT_QUERY,
	blockPageGestures,
	coverLost,
	createCoverGuard,
	createFullscreenKeeper,
	enterFullscreen,
	lockScroll,
	renewCover,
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

const LOST = {
	innerWidth: 785,
	innerHeight: 390,
	screenWidth: 390,
	screenHeight: 844,
	insets: [0, 0, 0, 0] as [number, number, number, number]
};

describe('coverLost', () => {
	it('sees a landscape page narrower than the screen with no safe area', () => {
		expect(coverLost(LOST)).toBe(true);
		expect(coverLost({ ...LOST, innerWidth: 814 })).toBe(true);
		expect(coverLost({ ...LOST, screenWidth: 844, screenHeight: 390 })).toBe(true);
	});

	it('accepts a page that covers the screen within 30 px', () => {
		expect(coverLost({ ...LOST, innerWidth: 844 })).toBe(false);
		expect(coverLost({ ...LOST, innerWidth: 815 })).toBe(false);
	});

	it('ignores portrait', () => {
		expect(coverLost({ ...LOST, innerWidth: 300, innerHeight: 844 })).toBe(false);
	});

	it('trusts any safe area', () => {
		for (const side of [0, 1, 2, 3]) {
			const insets: [number, number, number, number] = [0, 0, 0, 0];
			insets[side] = 1;
			expect(coverLost({ ...LOST, insets })).toBe(false);
		}
	});
});

describe('renewCover', () => {
	function setup(content: string) {
		const meta = { content };
		const queued: (() => void)[] = [];
		renewCover(meta, (run) => queued.push(run));
		return { meta, queued };
	}

	it('drops the cover, then puts it back on the next frame', () => {
		const { meta, queued } = setup(GAME_VIEWPORT);
		expect(meta.content).not.toContain('viewport-fit');
		expect(meta.content).toContain('user-scalable=no');
		expect(queued).toHaveLength(1);
		queued[0]();
		expect(meta.content).toBe(GAME_VIEWPORT);
	});

	it('does not restore over a content changed in between', () => {
		const { meta, queued } = setup(GAME_VIEWPORT);
		meta.content = 'width=device-width';
		queued[0]();
		expect(meta.content).toBe('width=device-width');
	});

	it('does nothing without a cover to renew', () => {
		const { meta, queued } = setup('width=device-width, initial-scale=1');
		expect(meta.content).toBe('width=device-width, initial-scale=1');
		expect(queued).toHaveLength(0);
	});
});

describe('createCoverGuard', () => {
	const covered = { ...LOST, innerWidth: 844 };

	it('gives up after three tries', () => {
		const renew = vi.fn();
		const guard = createCoverGuard(renew);
		for (let i = 0; i < 5; i += 1) guard.check(LOST);
		expect(renew).toHaveBeenCalledTimes(3);
	});

	it('starts over once covered again or after a turn', () => {
		const renew = vi.fn();
		const guard = createCoverGuard(renew);
		for (let i = 0; i < 4; i += 1) guard.check(LOST);
		guard.check(covered);
		expect(renew).toHaveBeenCalledTimes(3);
		for (let i = 0; i < 4; i += 1) guard.check(LOST);
		expect(renew).toHaveBeenCalledTimes(6);
		guard.reset();
		guard.check(LOST);
		expect(renew).toHaveBeenCalledTimes(7);
	});
});

describe('blockPageGestures', () => {
	function setup() {
		const listeners = new Map<string, { run: (event: Event) => void; options: unknown }>();
		const target = {
			addEventListener: (name: string, run: (event: Event) => void, options?: unknown) => {
				listeners.set(name, { run, options });
			},
			removeEventListener: (name: string) => {
				listeners.delete(name);
			}
		} as unknown as EventTarget;
		const release = blockPageGestures(target);
		const prevented = (name: string, field = false) => {
			const preventDefault = vi.fn();
			listeners.get(name)?.run({
				type: name,
				target: { closest: () => (field ? {} : null) },
				preventDefault
			} as unknown as Event);
			return preventDefault.mock.calls.length === 1;
		};
		return { listeners, release, prevented };
	}

	const BLOCKED = ['gesturestart', 'gesturechange', 'touchmove', 'dblclick'];

	it('cancels zoom and scroll gestures with non passive listeners', () => {
		const { listeners, prevented } = setup();
		for (const name of BLOCKED) {
			expect(prevented(name)).toBe(true);
			expect(listeners.get(name)?.options).toEqual({ passive: false });
		}
	});

	it('lets a finger move inside a text field', () => {
		const { prevented } = setup();
		expect(prevented('touchmove', true)).toBe(false);
	});

	it('removes every listener', () => {
		const { listeners, release } = setup();
		release();
		expect(listeners.size).toBe(0);
	});
});

describe('lockScroll', () => {
	it('stops scrolling and restores the previous styles', () => {
		const style = { overflow: 'auto', overscrollBehavior: '' };
		const release = lockScroll({ style });
		expect(style).toEqual({ overflow: 'hidden', overscrollBehavior: 'none' });
		release();
		expect(style).toEqual({ overflow: 'auto', overscrollBehavior: '' });
	});
});

describe('createFullscreenKeeper', () => {
	function setup() {
		const page: { fullscreenElement: object | null } = { fullscreenElement: null };
		const clock = { now: 10000 };
		const requestFullscreen = vi.fn(() => Promise.resolve());
		const granted = vi.fn();
		const touch = createFullscreenKeeper(
			page,
			{ requestFullscreen },
			granted,
			() => clock.now
		);
		const lift = (isTrusted = true) => touch({ isTrusted });
		return { page, clock, requestFullscreen, granted, lift };
	}

	it('requests on the first touch, even when already fullscreen', async () => {
		const { page, requestFullscreen, granted, lift } = setup();
		page.fullscreenElement = {};
		lift();
		await Promise.resolve();
		expect(requestFullscreen).toHaveBeenCalledOnce();
		expect(granted).toHaveBeenCalledOnce();
	});

	it('asks again only once fullscreen is left, at most every 2 s', () => {
		const { page, clock, requestFullscreen, lift } = setup();
		lift();
		page.fullscreenElement = {};
		clock.now += 5000;
		lift();
		expect(requestFullscreen).toHaveBeenCalledTimes(1);
		page.fullscreenElement = null;
		lift();
		expect(requestFullscreen).toHaveBeenCalledTimes(2);
		clock.now += 1999;
		lift();
		expect(requestFullscreen).toHaveBeenCalledTimes(2);
		clock.now += 1;
		lift();
		expect(requestFullscreen).toHaveBeenCalledTimes(3);
	});

	it('ignores synthetic lifts', () => {
		const { requestFullscreen, lift } = setup();
		lift(false);
		expect(requestFullscreen).not.toHaveBeenCalled();
	});
});
