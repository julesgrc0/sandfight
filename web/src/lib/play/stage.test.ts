import { describe, expect, it, vi } from 'vitest';
import { keyboardOnly, lockLandscape, stageSize } from './stage';

describe('stageSize', () => {
	const phone = { width: 390, height: 844 };
	const lying = { width: 844, height: 390 };

	it('keeps the landscape resolution of the screen behind the browser bars', () => {
		expect(stageSize({ width: 390, height: 664 }, phone, true)).toEqual(lying);
	});

	it('reads a screen given either way round', () => {
		expect(stageSize({ width: 390, height: 664 }, lying, true)).toEqual(lying);
	});

	it('gives the coming landscape size without bars', () => {
		expect(stageSize(phone, phone, true)).toEqual(lying);
	});

	it('keeps the size of a window that shares the screen', () => {
		const tablet = { width: 1366, height: 1024 };
		expect(stageSize({ width: 500, height: 900 }, tablet, true)).toEqual({
			width: 900,
			height: 500
		});
	});

	it('never gets shorter than the page', () => {
		expect(stageSize(phone, { width: 390, height: 700 }, true)).toEqual(lying);
	});

	it('keeps the size in landscape and on a desktop', () => {
		expect(stageSize(lying, lying, false)).toEqual(lying);
		expect(stageSize({ width: 600, height: 900 }, phone, false)).toEqual({
			width: 600,
			height: 900
		});
		expect(stageSize(lying, lying, true)).toEqual(lying);
	});

	it('keeps a square as it is', () => {
		const square = { width: 500, height: 500 };
		expect(stageSize(square, square, true)).toEqual(square);
		expect(stageSize(square, square, false)).toEqual(square);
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
