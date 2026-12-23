export const GAME_VIEWPORT =
	'width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no, viewport-fit=cover';

export const PORTRAIT_QUERY = '(max-aspect-ratio: 4/5) and (pointer: coarse)';

type ViewportMeta = { content: string };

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
	canvas.addEventListener('touchend', onLift, true);
	canvas.addEventListener('touchcancel', onLift, true);
	return () => {
		canvas.removeEventListener('touchend', onLift, true);
		canvas.removeEventListener('touchcancel', onLift, true);
	};
}
