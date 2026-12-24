import { describe, expect, it, vi } from 'vitest';
import { keyboardOnly, lockLandscape, stageOf, stageSize } from './stage';

describe('stageOf', () => {
	it.each([
		['loading', false, 'loading'],
		['loading', true, 'loading'],
		['playing', false, 'playing'],
		['playing', true, 'rotate'],
		['error', false, 'error'],
		['error', true, 'error']
	] as const)('phase %s, portrait %s gives %s', (phase, portrait, stage) => {
		expect(stageOf(phase, portrait)).toBe(stage);
	});
});

describe('stageSize', () => {
	it('gives the coming landscape size while a phone is upright', () => {
		expect(stageSize(390, 844, true)).toEqual({ width: 844, height: 390 });
	});

	it('keeps the size in landscape and on a desktop', () => {
		expect(stageSize(844, 390, false)).toEqual({ width: 844, height: 390 });
		expect(stageSize(600, 900, false)).toEqual({ width: 600, height: 900 });
		expect(stageSize(844, 390, true)).toEqual({ width: 844, height: 390 });
	});

	it('keeps a square as it is', () => {
		expect(stageSize(500, 500, true)).toEqual({ width: 500, height: 500 });
		expect(stageSize(500, 500, false)).toEqual({ width: 500, height: 500 });
	});
});

describe('keyboardOnly', () => {
	const before = { width: 844, height: 390 };

	it('holds the layout while the keyboard eats only height', () => {
		expect(keyboardOnly(true, before, { width: 844, height: 200 })).toBe(true);
	});

	it('follows a rotation even with a field active', () => {
		expect(keyboardOnly(true, before, { width: 390, height: 200 })).toBe(false);
	});

	it('follows again once the keyboard is gone', () => {
		expect(keyboardOnly(true, before, { width: 844, height: 390 })).toBe(false);
		expect(keyboardOnly(true, before, { width: 844, height: 420 })).toBe(false);
	});

	it('follows every change without an active field', () => {
		expect(keyboardOnly(false, before, { width: 844, height: 200 })).toBe(false);
	});
});

describe('lockLandscape', () => {
	it('does nothing when the API is missing', async () => {
		await expect(lockLandscape(undefined)).resolves.toBe(false);
		await expect(lockLandscape({})).resolves.toBe(false);
	});

	it('locks the screen in landscape', async () => {
		const lock = vi.fn(() => Promise.resolve());
		await expect(lockLandscape({ lock })).resolves.toBe(true);
		expect(lock).toHaveBeenCalledWith('landscape');
	});

	it('ignores a refused lock', async () => {
		const lock = vi.fn(() => Promise.reject(new Error('refused')));
		await expect(lockLandscape({ lock })).resolves.toBe(false);
		expect(lock).toHaveBeenCalledOnce();
	});
});
