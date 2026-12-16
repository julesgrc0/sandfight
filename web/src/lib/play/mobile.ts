export const GAME_VIEWPORT =
	'width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no, viewport-fit=cover';

export const PORTRAIT_QUERY = '(orientation: portrait) and (pointer: coarse)';

type ViewportMeta = { content: string };

type FullscreenTarget = { requestFullscreen?: () => Promise<void> };

export function lockViewport(meta: ViewportMeta, locked: string = GAME_VIEWPORT): () => void {
	const previous = meta.content;
	meta.content = locked;
	return () => {
		meta.content = previous;
	};
}

export function enterFullscreen(target: FullscreenTarget): boolean {
	if (typeof target.requestFullscreen !== 'function') return false;
	target.requestFullscreen().catch(() => {});
	return true;
}
