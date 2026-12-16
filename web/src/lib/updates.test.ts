import { describe, expect, it } from 'vitest';
import { UPDATE_INTERVAL_MS, shouldReloadOnControllerChange, updateDue } from './updates';

describe('updateDue', () => {
	it('is due when no check happened yet', () => {
		expect(updateDue(null, 1000)).toBe(true);
	});

	it('waits five minutes between checks', () => {
		expect(updateDue(1000, 1000 + UPDATE_INTERVAL_MS - 1)).toBe(false);
		expect(updateDue(1000, 1000 + UPDATE_INTERVAL_MS)).toBe(true);
	});
});

describe('shouldReloadOnControllerChange', () => {
	it('reloads outside the game once', () => {
		expect(shouldReloadOnControllerChange('/', false)).toBe(true);
		expect(shouldReloadOnControllerChange('/', true)).toBe(false);
	});

	it('never reloads during a game', () => {
		expect(shouldReloadOnControllerChange('/play', false)).toBe(false);
	});
});
