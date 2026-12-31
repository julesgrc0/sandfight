import type { SafeArea } from './safe-area';

export const GAME_VIEWPORT =
	'width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no, viewport-fit=cover';

export const PORTRAIT_QUERY = '(max-aspect-ratio: 4/5) and (pointer: coarse)';

const COVER = 'viewport-fit=cover';
const MISSING_WIDTH = 30;
const COVER_TRIES = 3;
export const COVER_SETTLE = 400;
export const COVER_HOLD = 120;
const FULLSCREEN_PAUSE = 2000;
const PAGE_GESTURES = ['gesturestart', 'gesturechange', 'touchmove', 'dblclick'];
const capture = { capture: true };

export const TEXT_FIELDS = 'input, textarea, [contenteditable]';

type ViewportMeta = { content: string };

type CoverView = {
	innerWidth: number;
	innerHeight: number;
	screenWidth: number;
	screenHeight: number;
	insets: SafeArea | readonly number[];
};

type Scrollable = { style: { overflow: string; overscrollBehavior: string } };

type FullscreenTarget = { requestFullscreen?: () => Promise<void> };

export function lockViewport(meta: ViewportMeta, locked: string = GAME_VIEWPORT): () => void {
	const previous = meta.content;
	meta.content = locked;
	return () => {
		meta.content = previous;
	};
}

export function enterFullscreen(target: FullscreenTarget, granted: () => void = () => {}): boolean {
	if (typeof target.requestFullscreen !== 'function') return false;
	target
		.requestFullscreen()
		.then(granted)
		.catch(() => {});
	return true;
}

export function createFullscreenKeeper(
	page: { fullscreenElement: unknown },
	target: FullscreenTarget,
	granted: () => void,
	now: () => number = Date.now
): (event: { isTrusted: boolean }) => void {
	let asked: number | undefined;
	return (event) => {
		if (!event.isTrusted) return;
		const at = now();
		if (asked !== undefined && (page.fullscreenElement || at - asked < FULLSCREEN_PAUSE)) return;
		asked = at;
		enterFullscreen(target, granted);
	};
}

export function coverLost(view: CoverView): boolean {
	const longSide = Math.max(view.screenWidth, view.screenHeight);
	return (
		view.innerWidth > view.innerHeight &&
		longSide - view.innerWidth >= MISSING_WIDTH &&
		view.insets.every((inset) => inset === 0)
	);
}

export function islandGap(view: CoverView): { left: number; right: number } {
	const [left, , right] = view.insets;
	const side = Math.max(left, right);
	const missing = Math.max(view.screenWidth, view.screenHeight) - view.innerWidth;
	const shifted =
		view.innerWidth > view.innerHeight && side > 0 && missing >= MISSING_WIDTH + side;
	return shifted ? { left, right } : { left: 0, right: 0 };
}

export function reachableInsets(view: CoverView): SafeArea {
	const [left, top, right, bottom] = view.insets;
	const missing = Math.max(view.screenWidth, view.screenHeight) - view.innerWidth;
	const shortened =
		view.innerWidth > view.innerHeight && left > 0 !== right > 0 && missing >= MISSING_WIDTH;
	const side = Math.max(left, right);
	return shortened ? [side, top, side, bottom] : [left, top, right, bottom];
}

export function renewCover(meta: ViewportMeta): () => void {
	const full = meta.content;
	const parts = full.split(',').map((part) => part.trim());
	if (!parts.includes(COVER)) return () => {};
	const stripped = parts.filter((part) => part !== COVER).join(', ');
	meta.content = stripped;
	return () => {
		if (meta.content === stripped) meta.content = full;
	};
}

type CoverRepair = {
	read: () => CoverView | undefined;
	renew: () => () => void;
};

export function createCoverGuard({ read, renew }: CoverRepair) {
	let tries = 0;
	let waiting: ReturnType<typeof setTimeout> | undefined;
	let holding: ReturnType<typeof setTimeout> | undefined;
	let restore: (() => void) | undefined;
	const putBack = () => {
		restore?.();
		restore = undefined;
	};
	const request = () => {
		if (restore) return;
		clearTimeout(waiting);
		waiting = setTimeout(check, COVER_SETTLE);
	};
	const check = () => {
		const view = read();
		if (!view) return;
		if (!coverLost(view)) {
			tries = 0;
		} else if (tries < COVER_TRIES) {
			tries += 1;
			restore = renew();
			holding = setTimeout(() => {
				putBack();
				request();
			}, COVER_HOLD);
		}
	};
	return {
		request,
		reset() {
			tries = 0;
		},
		remove() {
			clearTimeout(waiting);
			clearTimeout(holding);
			putBack();
		}
	};
}

export function blockPageGestures(target: EventTarget): () => void {
	const block = (event: Event) => {
		const element = event.target as Element | null;
		if (event.type === 'touchmove' && element?.closest?.(TEXT_FIELDS)) return;
		event.preventDefault();
	};
	for (const type of PAGE_GESTURES) target.addEventListener(type, block, { passive: false });
	return () => {
		for (const type of PAGE_GESTURES) target.removeEventListener(type, block);
	};
}

export function lockScroll(...elements: Scrollable[]): () => void {
	const previous = elements.map(({ style }) => ({
		overflow: style.overflow,
		overscrollBehavior: style.overscrollBehavior
	}));
	for (const { style } of elements) {
		style.overflow = 'hidden';
		style.overscrollBehavior = 'none';
	}
	return () => {
		elements.forEach(({ style }, index) => Object.assign(style, previous[index]));
	};
}

export function liftedOneByOne<T>(touches: T[], changed: T[]): { touches: T[]; changed: T[] }[] {
	return changed.map((touch, index) => ({
		touches: [...touches, ...changed.slice(index + 1)],
		changed: [touch]
	}));
}

function syntheticLift(event: TouchEvent, touches: Touch[], changed: Touch[]): Event {
	const lift = new Event('touchend', { bubbles: true, cancelable: true });
	const read = {
		touches,
		targetTouches: touches,
		changedTouches: changed,
		ctrlKey: event.ctrlKey,
		shiftKey: event.shiftKey,
		altKey: event.altKey,
		metaKey: event.metaKey
	};
	for (const [name, value] of Object.entries(read)) Object.defineProperty(lift, name, { value });
	return lift;
}

export function splitLiftedTouches(canvas: HTMLElement): () => void {
	const onLift = (event: TouchEvent) => {
		if (!event.isTrusted) return;
		if (event.type === 'touchend' && event.changedTouches.length < 2) return;
		const lifts = liftedOneByOne([...event.touches], [...event.changedTouches]).map((step) =>
			syntheticLift(event, step.touches, step.changed)
		);
		event.stopImmediatePropagation();
		if (event.cancelable) event.preventDefault();
		for (const lift of lifts) canvas.dispatchEvent(lift);
	};
	canvas.addEventListener('touchend', onLift, capture);
	canvas.addEventListener('touchcancel', onLift, capture);
	return () => {
		canvas.removeEventListener('touchend', onLift, capture);
		canvas.removeEventListener('touchcancel', onLift, capture);
	};
}
