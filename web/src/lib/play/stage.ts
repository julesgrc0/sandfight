export type Phase = 'loading' | 'playing' | 'error';

type Size = { width: number; height: number };

type LockableOrientation = { lock?: (kind: 'landscape') => Promise<void> };

export function stageScale(page: Size, screen: Size, portrait: boolean, density: number): number {
	const length = Math.max(screen.width, screen.height);
	const spansScreen = Math.abs(page.width - Math.min(screen.width, screen.height)) <= 1;
	const readable = Number.isFinite(density) && density >= 1;
	if (!portrait || !spansScreen || page.height >= length || !readable) return 1;
	return Math.min(1, Math.max(1, Math.floor((density * page.height) / length)) / density);
}

export function stageSize(page: Size, portrait: boolean, scale: number): Size {
	if (!portrait) return { width: page.width, height: page.height };
	const cover = (side: number) => Math.ceil(side / scale - 1e-6);
	return {
		width: cover(Math.max(page.width, page.height)),
		height: cover(Math.min(page.width, page.height))
	};
}

export function keyboardOnly(fieldActive: boolean, before: Size, now: Size): boolean {
	return fieldActive && now.width === before.width && now.height < before.height;
}

export async function lockLandscape(
	orientation: LockableOrientation | undefined
): Promise<boolean> {
	if (typeof orientation?.lock !== 'function') return false;
	try {
		await orientation.lock('landscape');
		return true;
	} catch {
		return false;
	}
}
