export type Phase = 'loading' | 'playing' | 'error';

type Size = { width: number; height: number };

type LockableOrientation = { lock?: (kind: 'landscape') => Promise<void> };

export function stageSize(width: number, height: number, portrait: boolean): Size {
	if (!portrait) return { width, height };
	return { width: Math.max(width, height), height: Math.min(width, height) };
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
