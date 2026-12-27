import { describe, expect, it, vi } from 'vitest';
import { keyboardOnly, lockLandscape, stageScale, stageSize, visiblePage } from './stage';

describe('stageScale', () => {
	const phone = { width: 390, height: 844 };
	const lying = { width: 844, height: 390 };
	const bars = { width: 390, height: 664 };

	it.each([
		[3, 2 / 3],
		[2, 1 / 2],
		[2.625, 2 / 2.625],
		[1, 1]
	])('lands on whole screen pixels at density %d', (density, scale) => {
		expect(stageScale(bars, phone, true, density)).toBe(scale);
	});

	it('keeps the full size without bars', () => {
		expect(stageScale(phone, phone, true, 2.625)).toBe(1);
	});

	it('reads a screen given either way round', () => {
		expect(stageScale(bars, lying, true, 3)).toBe(2 / 3);
	});

	it('keeps the size of a window that shares the screen', () => {
		const tablet = { width: 1366, height: 1024 };
		expect(stageScale({ width: 500, height: 900 }, tablet, true, 2)).toBe(1);
	});

	it('keeps the size on a flat stage', () => {
		expect(stageScale(bars, phone, false, 3)).toBe(1);
	});

	it('ignores an unreadable density', () => {
		expect(stageScale(bars, phone, true, Number.NaN)).toBe(1);
	});
});

describe('stageSize', () => {
	const lying = { width: 844, height: 390 };

	it('gives a landscape game with the proportions of the page', () => {
		expect(stageSize({ width: 390, height: 664 }, true, 2 / 3)).toEqual({
			width: 996,
			height: 585
		});
	});

	it('gives the coming landscape size without bars', () => {
		expect(stageSize({ width: 390, height: 844 }, true, 1)).toEqual(lying);
	});

	it('keeps the size on a flat stage', () => {
		expect(stageSize(lying, false, 1)).toEqual(lying);
		expect(stageSize({ width: 600, height: 900 }, false, 1)).toEqual({
			width: 600,
			height: 900
		});
	});

	it('keeps a square as it is', () => {
		const square = { width: 500, height: 500 };
		expect(stageSize(square, true, 1)).toEqual(square);
		expect(stageSize(square, false, 1)).toEqual(square);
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

describe('visiblePage', () => {
	const page = { width: 390, height: 844 };

	it('keeps the page without a visual viewport', () => {
		expect(visiblePage(page, null)).toEqual(page);
		expect(visiblePage(page, undefined)).toEqual(page);
	});

	it('stops at the browser bar', () => {
		expect(visiblePage(page, { width: 390, height: 760.6, scale: 1 })).toEqual({
			width: 390,
			height: 760
		});
	});

	it('keeps the page under a zoom', () => {
		expect(visiblePage(page, { width: 195, height: 422, scale: 2 })).toEqual(page);
	});

	it('never grows past the page', () => {
		expect(visiblePage(page, { width: 500, height: 900, scale: 1 })).toEqual(page);
	});

	it.each([
		{ width: 390, height: 400 },
		{ width: 190, height: 844 }
	])('keeps the page when less than half of it is seen %o', (view) => {
		expect(visiblePage(page, { ...view, scale: 1 })).toEqual(page);
	});
});
