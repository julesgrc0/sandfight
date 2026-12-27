import { describe, expect, it, vi } from 'vitest';
import { TURNED_KEY, createTurnReload } from './resume';

function memory() {
	const items = new Map<string, string>();
	return {
		items,
		getItem: (key: string) => items.get(key) ?? null,
		setItem: (key: string, value: string) => void items.set(key, value),
		removeItem: (key: string) => void items.delete(key)
	};
}

function page(storage = memory(), running = true) {
	const reload = vi.fn();
	const state = { running };
	const turn = createTurnReload({ storage, reload, running: () => state.running });
	return { storage, reload, state, turn };
}

describe('createTurnReload', () => {
	it('asks the running game, which reloads once per rotation', () => {
		const { turn, reload, storage } = page();
		turn.turned();
		expect(turn.bridge.wanted()).toBe(false);
		turn.check(true);
		turn.check(true);
		expect(turn.bridge.wanted()).toBe(true);
		expect(reload).not.toHaveBeenCalled();
		turn.bridge.reload();
		expect(reload).toHaveBeenCalledTimes(1);
		expect(storage.items.has(TURNED_KEY)).toBe(true);
		turn.check(true);
		expect(turn.bridge.wanted()).toBe(false);
		turn.bridge.reload();
		expect(reload).toHaveBeenCalledTimes(1);
	});

	it('does not insist when the band survives the reload, until the next rotation', () => {
		const storage = memory();
		storage.setItem(TURNED_KEY, '1');
		const { turn, reload, state } = page(storage);
		expect(turn.repeated).toBe(true);
		expect(storage.items.has(TURNED_KEY)).toBe(false);
		turn.check(true);
		expect(turn.bridge.wanted()).toBe(false);
		state.running = false;
		turn.check(true);
		expect(reload).not.toHaveBeenCalled();
		state.running = true;
		turn.turned();
		turn.check(true);
		expect(turn.bridge.wanted()).toBe(true);
	});

	it('drops the request when the band goes away or the phone turns again', () => {
		const { turn } = page();
		expect(turn.repeated).toBe(false);
		turn.check(true);
		turn.check(false);
		expect(turn.bridge.wanted()).toBe(false);
		turn.check(true);
		turn.turned();
		expect(turn.bridge.wanted()).toBe(false);
	});

	it('reloads at once, only once, while the game is not running yet', () => {
		const { turn, reload, storage } = page(memory(), false);
		turn.check(true);
		turn.check(true);
		expect(reload).toHaveBeenCalledTimes(1);
		expect(storage.items.get(TURNED_KEY)).toBeDefined();
	});

	it('does nothing without a band', () => {
		const { turn, reload } = page(memory(), false);
		turn.turned();
		turn.check(false);
		expect(reload).not.toHaveBeenCalled();
	});

	it.each(['getItem', 'setItem', 'removeItem'] as const)(
		'never reloads when %s throws, so that the page cannot loop',
		(broken) => {
			const storage = memory();
			storage[broken] = () => {
				throw new Error('refused');
			};
			const { turn, reload, state } = page(storage);
			turn.turned();
			turn.check(true);
			turn.bridge.reload();
			state.running = false;
			turn.turned();
			turn.check(true);
			expect(reload).not.toHaveBeenCalled();
			expect(turn.bridge.wanted()).toBe(false);
		}
	);

	it('tells that the page reloads', () => {
		const { turn, reload } = page();
		turn.check(true);
		expect(turn.bridge.reload()).toBe(true);
		expect(reload).toHaveBeenCalledTimes(1);
	});

	it('tells that nothing reloads when the marker cannot be written', () => {
		const storage = memory();
		storage.setItem = () => {
			throw new Error('full');
		};
		const { turn, reload } = page(storage);
		turn.check(true);
		expect(turn.bridge.reload()).toBe(false);
		expect(reload).not.toHaveBeenCalled();
	});

	it('tells that nothing reloads a second time', () => {
		const { turn, reload } = page();
		turn.check(true);
		turn.bridge.reload();
		expect(turn.bridge.reload()).toBe(false);
		expect(reload).toHaveBeenCalledTimes(1);
	});
});
