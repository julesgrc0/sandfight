import { describe, expect, it, vi } from 'vitest';
import { createTextBridge, liftFor, limitBytes, placement, type TextField } from './text';

class FakeInput {
	tagName = 'INPUT';
	value = '';
	type = '';
	className = '';
	style: Record<string, string> = {};
	attributes: Record<string, string> = {};
	removed = false;
	listeners = new Map<string, () => void>();
	constructor(private page: { activeElement: unknown }) {}
	setAttribute(name: string, value: string) {
		this.attributes[name] = value;
	}
	addEventListener(name: string, listener: () => void) {
		this.listeners.set(name, listener);
	}
	getBoundingClientRect() {
		return { bottom: 0 };
	}
	focus() {
		this.page.activeElement = this;
	}
	blur() {
		this.page.activeElement = null;
		this.listeners.get('blur')?.();
	}
	remove() {
		this.removed = true;
	}
	type_(value: string) {
		this.value = value;
		this.listeners.get('input')?.();
	}
}

const FIELDS: TextField[] = [
	{ x: 100, y: 40, width: 200, height: 30, label: 'Code ou lien', value: '', maxLength: 159 },
	{ x: 100, y: 100, width: 200, height: 30, label: 'Votre nom', value: 'Joueur', maxLength: 5 }
];

function setup() {
	const page = { activeElement: null as unknown };
	const inputs: FakeInput[] = [];
	const listeners = new Map<string, (event: unknown) => void>();
	const canvas = {
		width: 800,
		height: 400,
		clientWidth: 400,
		clientHeight: 200,
		focus: vi.fn()
	};
	const text = createTextBridge({
		canvas: canvas as unknown as HTMLCanvasElement,
		host: { append: () => {}, style: { transform: '' } } as unknown as HTMLElement,
		document: page as unknown as Document,
		window: {
			addEventListener: (name: string, listener: (event: unknown) => void) => {
				listeners.set(name, listener);
			},
			removeEventListener: (name: string) => {
				listeners.delete(name);
			},
			visualViewport: null
		} as unknown as Window,
		create: () => {
			const input = new FakeInput(page);
			inputs.push(input);
			return input as unknown as HTMLInputElement;
		},
		raise: (lift) => `translateY(-${lift}px)`
	});
	const tap = (type: string, target: unknown) => {
		const event = {
			type,
			target,
			preventDefault: vi.fn(),
			stopPropagation: vi.fn(),
			stopImmediatePropagation: vi.fn()
		};
		listeners.get(type)?.(event);
		return event;
	};
	const press = (
		type: string,
		target: unknown,
		key: string,
		isComposing = false,
		keyCode = 0
	) => {
		const event = {
			type,
			target,
			key,
			isComposing,
			keyCode,
			preventDefault: vi.fn(),
			stopImmediatePropagation: vi.fn()
		};
		listeners.get(type)?.(event);
		return event;
	};
	return { ...text, page, inputs, listeners, canvas, press, tap };
}

describe('placement', () => {
	it('converts game pixels to CSS pixels', () => {
		expect(
			placement(FIELDS[0], { width: 800, height: 400 }, { width: 400, height: 200 })
		).toEqual({ left: 50, top: 20, width: 100, height: 15 });
	});
});

describe('limitBytes', () => {
	it('cuts on a character boundary', () => {
		expect(limitBytes('abété', 4)).toBe('abé');
		expect(limitBytes('abété', 3)).toBe('ab');
		expect(limitBytes('abc', 8)).toBe('abc');
	});
});

describe('liftFor', () => {
	it('lifts only what the keyboard hides', () => {
		expect(liftFor(300, 200)).toBe(100);
		expect(liftFor(150, 200)).toBe(0);
	});
});

describe('createTextBridge', () => {
	it('reads nothing without fields', () => {
		expect(setup().bridge.read()).toBeNull();
	});

	it('places one labelled input per field', () => {
		const { bridge, inputs } = setup();
		bridge.show(FIELDS);
		bridge.show(FIELDS);
		expect(inputs).toHaveLength(2);
		expect(inputs[1].style).toMatchObject({
			left: '50px',
			top: '50px',
			width: '100px',
			height: '15px'
		});
		expect(inputs[0].attributes['aria-label']).toBe('Code ou lien');
		expect(inputs[0].attributes.enterkeyhint).toBe('done');
		expect(inputs[1].value).toBe('Joueur');
	});

	it('leaves the focused value alone and limits it in bytes', () => {
		const { bridge, inputs } = setup();
		bridge.show(FIELDS);
		inputs[1].focus();
		inputs[1].type_('héhé');
		expect(inputs[1].value).toBe('héh');
		bridge.show(FIELDS);
		expect(bridge.read()).toEqual({ focused: 1, values: ['', 'héh'] });
	});

	it('blurs on Enter and hands the focus back', () => {
		vi.useFakeTimers();
		const { bridge, inputs, press, canvas, page } = setup();
		bridge.show(FIELDS);
		inputs[0].focus();
		const event = press('keydown', inputs[0], 'Enter');
		expect(event.stopImmediatePropagation).toHaveBeenCalled();
		expect(page.activeElement).toBeNull();
		vi.runAllTimers();
		expect(canvas.focus).toHaveBeenCalledOnce();
		expect(bridge.read()).toEqual({ focused: -1, values: ['', 'Joueur'] });
		vi.useRealTimers();
	});

	it.each(['pointerdown', 'touchstart'])(
		'closes the keyboard on a %s outside the fields without swallowing it',
		async (type) => {
			vi.useFakeTimers();
			const { bridge, inputs, tap, canvas, page } = setup();
			bridge.show(FIELDS);
			inputs[0].focus();
			const event = tap(type, canvas);
			expect(page.activeElement).toBeNull();
			expect(event.preventDefault).not.toHaveBeenCalled();
			expect(event.stopPropagation).not.toHaveBeenCalled();
			expect(event.stopImmediatePropagation).not.toHaveBeenCalled();
			vi.runAllTimers();
			expect(canvas.focus).toHaveBeenCalledOnce();
			vi.useRealTimers();
		}
	);

	it('keeps the keyboard open when moving to another field', () => {
		const { bridge, inputs, tap, page } = setup();
		bridge.show(FIELDS);
		inputs[0].focus();
		tap('pointerdown', inputs[1]);
		tap('touchstart', inputs[1]);
		expect(page.activeElement).toBe(inputs[0]);
	});

	it('closes the field on Escape', () => {
		const { bridge, inputs, press, page } = setup();
		bridge.show(FIELDS);
		inputs[0].focus();
		const event = press('keydown', inputs[0], 'Escape');
		expect(event.stopImmediatePropagation).toHaveBeenCalled();
		expect(page.activeElement).toBeNull();
	});

	it('ignores Enter while composing', () => {
		const { bridge, inputs, press, page } = setup();
		bridge.show(FIELDS);
		inputs[0].focus();
		press('keydown', inputs[0], 'Enter', true);
		expect(page.activeElement).toBe(inputs[0]);
	});

	it('ignores the Enter that Safari sends to end a composition', () => {
		const { bridge, inputs, press, page } = setup();
		bridge.show(FIELDS);
		inputs[0].focus();
		press('keydown', inputs[0], 'Enter', false, 229);
		expect(page.activeElement).toBe(inputs[0]);
		press('keydown', inputs[0], 'Enter', false, 13);
		expect(page.activeElement).toBeNull();
	});

	it('keeps input keys away from the game and lets the others through', () => {
		const { bridge, inputs, press } = setup();
		bridge.show(FIELDS);
		for (const type of ['keydown', 'keypress', 'keyup']) {
			expect(press(type, inputs[0], 'a').stopImmediatePropagation).toHaveBeenCalled();
			expect(press(type, { tagName: 'CANVAS' }, 'a').stopImmediatePropagation).not.toHaveBeenCalled();
		}
	});

	it('removes the inputs when hidden and its listeners when removed', () => {
		const { bridge, inputs, listeners, remove } = setup();
		bridge.show(FIELDS);
		inputs[0].focus();
		bridge.hide();
		expect(inputs.every((input) => input.removed)).toBe(true);
		expect(bridge.read()).toBeNull();
		remove();
		expect(listeners.size).toBe(0);
	});
});

describe('keyboard lift', () => {
	function lifted(raise: (lift: number) => string, fieldBottom = 400) {
		const page = { activeElement: null as unknown };
		const host = { append: () => {}, style: { transform: '' } };
		const inputs: FakeInput[] = [];
		const viewport = {
			offsetTop: 0,
			height: 300,
			addEventListener: () => {},
			removeEventListener: () => {}
		};
		const { bridge } = createTextBridge({
			canvas: {
				width: 800,
				height: 400,
				clientWidth: 400,
				clientHeight: 200,
				focus: () => {}
			} as unknown as HTMLCanvasElement,
			host: host as unknown as HTMLElement,
			document: page as unknown as Document,
			window: {
				addEventListener: () => {},
				removeEventListener: () => {},
				visualViewport: viewport
			} as unknown as Window,
			create: () => {
				const input = new FakeInput(page);
				input.getBoundingClientRect = () => ({ bottom: fieldBottom });
				inputs.push(input);
				return input as unknown as HTMLInputElement;
			},
			raise
		});
		bridge.show(FIELDS);
		inputs[0].focus();
		inputs[0].listeners.get('focus')?.();
		return host.style.transform;
	}

	it('moves the host by what the page asks for the hidden height', () => {
		const raise = vi.fn((lift: number) => `raised ${lift}`);
		expect(lifted(raise)).toBe('raised 100');
		expect(raise).toHaveBeenCalledExactlyOnceWith(100);
	});

	it('asks nothing for a visible field', () => {
		const raise = vi.fn(() => 'raised');
		expect(lifted(raise, 200)).toBe('');
		expect(raise).not.toHaveBeenCalled();
	});
});
