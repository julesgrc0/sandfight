import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
	GAME_VIEWPORT,
	PORTRAIT_QUERY,
	blockPageGestures,
	COVER_HOLD,
	COVER_SETTLE,
	coverLost,
	createCoverGuard,
	createFullscreenKeeper,
	enterFullscreen,
	islandGap,
	reachableInsets,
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
		expect(meta.content).not.toContain('minimum-scale');
		expect(meta.content).toContain('viewport-fit=cover');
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

describe('islandGap', () => {
	const view = (
		innerWidth: number,
		innerHeight: number,
		insets: [number, number, number, number],
		screenWidth = 393,
		screenHeight = 852
	) => ({ innerWidth, innerHeight, screenWidth, screenHeight, insets });
	const none = { left: 0, right: 0 };

	it('gives back the side of the island that the page lost', () => {
		expect(islandGap(view(725, 331, [59, 0, 0, 20]))).toEqual({ left: 59, right: 0 });
		expect(islandGap(view(725, 331, [0, 0, 59, 20]))).toEqual({ left: 0, right: 59 });
		expect(islandGap(view(742, 331, [62, 0, 0, 20], 402, 874))).toEqual({ left: 62, right: 0 });
	});

	it('leaves a healthy page where it is', () => {
		expect(islandGap(view(784, 331, [59, 0, 0, 20]))).toEqual(none);
		expect(islandGap(view(804, 331, [62, 0, 0, 20], 402, 874))).toEqual(none);
		expect(islandGap(view(852, 393, [59, 0, 59, 20]))).toEqual(none);
		expect(islandGap(view(725, 331, [0, 0, 0, 0]))).toEqual(none);
		expect(islandGap(view(393, 671, [0, 0, 0, 0]))).toEqual(none);
		expect(islandGap(view(393, 671, [59, 0, 0, 20]))).toEqual(none);
	});
});

describe('reachableInsets', () => {
	const view = (
		innerWidth: number,
		innerHeight: number,
		insets: [number, number, number, number],
		screenWidth = 852,
		screenHeight = 393
	) => ({ innerWidth, innerHeight, screenWidth, screenHeight, insets });

	it('mirrors the only side inset when a toolbar takes width', () => {
		expect(reachableInsets(view(784, 331, [59, 0, 0, 20]))).toEqual([59, 0, 59, 20]);
		expect(reachableInsets(view(784, 331, [0, 0, 59, 20]))).toEqual([59, 0, 59, 20]);
		expect(reachableInsets(view(784, 331, [59, 0, 0, 20], 393, 852))).toEqual([59, 0, 59, 20]);
	});

	it('leaves the insets of a page that has its whole width', () => {
		expect(reachableInsets(view(852, 393, [59, 0, 0, 20]))).toEqual([59, 0, 0, 20]);
		expect(reachableInsets(view(823, 393, [59, 0, 0, 20]))).toEqual([59, 0, 0, 20]);
	});

	it('leaves a page held upright', () => {
		expect(reachableInsets(view(393, 671, [59, 0, 0, 20]))).toEqual([59, 0, 0, 20]);
		expect(reachableInsets(view(393, 671, [0, 0, 0, 0]))).toEqual([0, 0, 0, 0]);
	});

	it('leaves insets present on both sides or on neither', () => {
		expect(reachableInsets(view(784, 331, [59, 0, 59, 20]))).toEqual([59, 0, 59, 20]);
		expect(reachableInsets(view(784, 331, [0, 0, 0, 20]))).toEqual([0, 0, 0, 20]);
	});
});

describe('renewCover', () => {
	it('drops the cover until the returned function puts it back', () => {
		const meta = { content: GAME_VIEWPORT };
		const restore = renewCover(meta);
		expect(meta.content).not.toContain('viewport-fit');
		expect(meta.content).toContain('user-scalable=no');
		restore();
		expect(meta.content).toBe(GAME_VIEWPORT);
	});

	it('does not restore over a content changed in between', () => {
		const meta = { content: GAME_VIEWPORT };
		const restore = renewCover(meta);
		meta.content = 'width=device-width';
		restore();
		expect(meta.content).toBe('width=device-width');
	});

	it('does nothing without a cover to renew', () => {
		const meta = { content: 'width=device-width, initial-scale=1' };
		const restore = renewCover(meta);
		expect(meta.content).toBe('width=device-width, initial-scale=1');
		restore();
		expect(meta.content).toBe('width=device-width, initial-scale=1');
	});
});

describe('createCoverGuard', () => {
	const covered = { ...LOST, innerWidth: 844 };

	beforeEach(() => {
		vi.useFakeTimers();
	});

	afterEach(() => {
		vi.useRealTimers();
	});

	function setup(start = LOST) {
		const page = { view: start };
		const restore = vi.fn();
		const read = vi.fn(() => page.view);
		const renew = vi.fn(() => restore);
		const guard = createCoverGuard({ read, renew });
		return { page, read, renew, restore, guard };
	}

	it('waits for the page to settle before one read', () => {
		const { guard, read } = setup(covered);
		for (let i = 0; i < 20; i += 1) {
			guard.request();
			vi.advanceTimersByTime(10);
		}
		vi.advanceTimersByTime(COVER_SETTLE - 11);
		expect(read).not.toHaveBeenCalled();
		vi.advanceTimersByTime(1);
		expect(read).toHaveBeenCalledOnce();
	});

	it('leaves alone safe areas that arrive late', () => {
		const { guard, page, renew } = setup();
		guard.request();
		vi.advanceTimersByTime(COVER_SETTLE - 1);
		page.view = { ...LOST, insets: [59, 0, 0, 0] };
		vi.advanceTimersByTime(10 * COVER_SETTLE);
		expect(renew).not.toHaveBeenCalled();
	});

	it('does nothing without a view to read', () => {
		const renew = vi.fn(() => () => {});
		const guard = createCoverGuard({ read: () => undefined, renew });
		guard.request();
		vi.advanceTimersByTime(10 * COVER_SETTLE);
		expect(renew).not.toHaveBeenCalled();
		expect(vi.getTimerCount()).toBe(0);
	});

	it('holds the cover away, then gives up after three tries', () => {
		const { guard, renew, restore } = setup();
		guard.request();
		vi.advanceTimersByTime(COVER_SETTLE);
		expect(renew).toHaveBeenCalledOnce();
		vi.advanceTimersByTime(COVER_HOLD - 1);
		expect(restore).not.toHaveBeenCalled();
		vi.advanceTimersByTime(1);
		expect(restore).toHaveBeenCalledOnce();
		vi.advanceTimersByTime(10 * (COVER_SETTLE + COVER_HOLD));
		expect(renew).toHaveBeenCalledTimes(3);
		expect(restore).toHaveBeenCalledTimes(3);
		expect(vi.getTimerCount()).toBe(0);
	});

	it('stops at the first try that covers the page', () => {
		const { guard, page, renew } = setup();
		guard.request();
		vi.advanceTimersByTime(COVER_SETTLE);
		page.view = covered;
		vi.advanceTimersByTime(10 * COVER_SETTLE);
		expect(renew).toHaveBeenCalledOnce();
	});

	it('ignores requests while the cover is away', () => {
		const { guard, read, renew, restore } = setup();
		guard.request();
		vi.advanceTimersByTime(COVER_SETTLE);
		guard.request();
		vi.advanceTimersByTime(COVER_HOLD);
		expect(restore).toHaveBeenCalledOnce();
		vi.advanceTimersByTime(COVER_SETTLE - 1);
		expect(read).toHaveBeenCalledOnce();
		expect(renew).toHaveBeenCalledOnce();
	});

	it('gives three tries again after a reset or a covered page', () => {
		const { guard, page, renew } = setup();
		const run = () => {
			guard.request();
			vi.advanceTimersByTime(10 * (COVER_SETTLE + COVER_HOLD));
		};
		run();
		run();
		expect(renew).toHaveBeenCalledTimes(3);
		guard.reset();
		run();
		expect(renew).toHaveBeenCalledTimes(6);
		page.view = covered;
		run();
		page.view = LOST;
		run();
		expect(renew).toHaveBeenCalledTimes(9);
	});

	it('puts the cover back and drops its timers when removed', () => {
		const { guard, restore } = setup();
		guard.request();
		vi.advanceTimersByTime(COVER_SETTLE);
		guard.remove();
		expect(restore).toHaveBeenCalledOnce();
		expect(vi.getTimerCount()).toBe(0);
	});

	it('drops a pending check when removed', () => {
		const { guard, read, restore } = setup();
		guard.request();
		guard.remove();
		expect(vi.getTimerCount()).toBe(0);
		expect(read).not.toHaveBeenCalled();
		expect(restore).not.toHaveBeenCalled();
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
