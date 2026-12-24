import { describe, expect, it } from 'vitest';
import { releaseLostButtons } from './buttons';

class Fake {
	listeners = new Map<string, Set<(event: Event) => void>>();
	received: { button: number; clientX: number; clientY: number }[] = [];
	addEventListener(type: string, listener: (event: Event) => void) {
		if (!this.listeners.has(type)) this.listeners.set(type, new Set());
		this.listeners.get(type)!.add(listener);
	}
	removeEventListener(type: string, listener: (event: Event) => void) {
		this.listeners.get(type)?.delete(listener);
	}
	dispatchEvent(event: Event) {
		this.received.push(event as unknown as MouseEvent);
		return true;
	}
	emit(type: string, event: object = {}) {
		for (const listener of this.listeners.get(type) ?? []) listener(event as Event);
	}
}

function setup() {
	const canvas = new Fake();
	const view = new Fake();
	const outside = new Fake();
	const remove = releaseLostButtons(
		canvas as unknown as EventTarget,
		view as unknown as EventTarget,
		(init) => init as unknown as Event
	);
	const press = (button: number) => canvas.emit('mousedown', { button, clientX: 10, clientY: 20 });
	const lift = (button: number, target: Fake) =>
		view.emit('mouseup', { button, target, clientX: 900, clientY: 30 });
	return { canvas, view, outside, remove, press, lift };
}

describe('releaseLostButtons', () => {
	it('sends the canvas the release of a button let go outside it', () => {
		const { canvas, outside, press, lift } = setup();
		press(2);
		lift(2, outside);
		expect(canvas.received).toMatchObject([{ button: 2, clientX: 900, clientY: 30 }]);
		lift(2, outside);
		expect(canvas.received).toHaveLength(1);
	});

	it('leaves a release on the canvas to the game', () => {
		const { canvas, view, press, lift } = setup();
		press(0);
		lift(0, canvas);
		view.emit('blur');
		expect(canvas.received).toEqual([]);
	});

	it('ignores a button pressed elsewhere', () => {
		const { canvas, view, outside, lift } = setup();
		lift(0, outside);
		view.emit('blur');
		expect(canvas.received).toEqual([]);
	});

	it('releases every held button where the pointer was when the window loses focus', () => {
		const { canvas, view, press } = setup();
		press(0);
		press(2);
		view.emit('mousemove', { clientX: 300, clientY: 40 });
		view.emit('blur');
		expect(canvas.received).toMatchObject([
			{ button: 0, clientX: 300, clientY: 40 },
			{ button: 2, clientX: 300, clientY: 40 }
		]);
		view.emit('blur');
		expect(canvas.received).toHaveLength(2);
	});

	it('stops listening once removed', () => {
		const { canvas, view, remove, press } = setup();
		remove();
		press(0);
		view.emit('blur');
		expect(canvas.received).toEqual([]);
	});
});
