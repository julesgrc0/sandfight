export type Phase = 'loading' | 'playing' | 'error';

type Size = { width: number; height: number };

type LockableOrientation = { lock?: (kind: 'landscape') => Promise<void> };

export function stageSize(page: Size, screen: Size, portrait: boolean): Size {
	if (!portrait) return { width: page.width, height: page.height };
	const length = Math.max(page.width, page.height);
	const height = Math.min(page.width, page.height);
	const spansScreen = Math.abs(page.width - Math.min(screen.width, screen.height)) <= 1;
	const width = spansScreen ? Math.max(length, screen.width, screen.height) : length;
	return { width, height };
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
