import { describe, expect, it } from 'vitest';
import {
	raiseStage,
	turnBox,
	turnInput,
	turnPoint,
	turnSafeArea,
	turnTouches,
	turnTransform
} from './quarter-turn';

const TURN = { across: 390, squash: 1 };
const BARS = { across: 390, squash: 664 / 844 };

const point = (clientX: number, clientY: number, scrollX = 0, scrollY = 0) => ({
	clientX,
	clientY,
	pageX: clientX + scrollX,
	pageY: clientY + scrollY
});

const finger = (identifier: number, clientX: number, clientY: number) =>
	({
		identifier,
		target: 'canvas',
		screenX: clientX + 1,
		screenY: clientY + 2,
		...point(clientX, clientY)
	}) as unknown as Touch;

const touchEvent = (type: string, touches: Touch[], isTrusted = true) =>
	({
		type,
		isTrusted,
		touches,
		targetTouches: touches,
		changedTouches: touches
	}) as unknown as TouchEvent;

describe('turnTransform', () => {
	it('turns a quarter clockwise and shifts back into the page', () => {
		expect(turnTransform(TURN)).toBe('matrix(0, 1, -1, 0, 390, 0)');
	});

	it('squashes the length of the game into the page', () => {
		expect(turnTransform({ across: 390, squash: 0.5 })).toBe('matrix(0, 0.5, -1, 0, 390, 0)');
	});
});

describe('turnPoint', () => {
	it.each([
		[0, 0, 0, 390],
		[390, 0, 0, 0],
		[0, 844, 844, 390],
		[390, 844, 844, 0],
		[100, 200, 200, 290]
	])('maps the screen point %d, %d to the game point %d, %d', (sx, sy, x, y) => {
		expect(turnPoint(point(sx, sy), TURN)).toEqual(point(x, y));
	});

	it('is undone by the inverse formula', () => {
		const { clientX, clientY } = turnPoint(point(123, 456), TURN);
		expect([TURN.across - clientY, clientX]).toEqual([123, 456]);
	});

	it('keeps the page scroll in pageX and pageY', () => {
		expect(turnPoint(point(100, 200, 7, 11), TURN)).toEqual({
			clientX: 200,
			clientY: 290,
			pageX: 207,
			pageY: 301
		});
	});

	it('unsquashes the length of the game', () => {
		const { clientX, clientY, pageX, pageY } = turnPoint(point(100, 332, 7, 11), BARS);
		expect(clientX).toBeCloseTo(422);
		expect(clientY).toBe(290);
		expect(pageX).toBeCloseTo(429);
		expect(pageY).toBe(301);
	});
});

describe('turnBox', () => {
	it('gives the game rectangle of a full screen canvas', () => {
		const box = { left: 0, top: 0, right: 390, width: 390, height: 844 };
		expect(turnBox(box, TURN)).toEqual({
			x: 0,
			y: 0,
			left: 0,
			top: 0,
			right: 844,
			bottom: 390,
			width: 844,
			height: 390
		});
	});

	it('moves left when the canvas is lifted on screen', () => {
		const box = { left: 0, top: -100, right: 390, width: 390, height: 844 };
		expect(turnBox(box, TURN)).toMatchObject({ left: -100, top: 0 });
	});

	it('gives the whole game behind the browser bars', () => {
		const box = { left: 0, top: 0, right: 390, width: 390, height: 664 };
		const game = turnBox(box, BARS);
		expect(game.x).toBeCloseTo(0);
		expect(game.y).toBeCloseTo(0);
		expect(game.width).toBeCloseTo(844);
		expect(game.height).toBeCloseTo(390);
	});
});

describe('turnSafeArea', () => {
	it('moves each inset to the side the game sees', () => {
		expect(turnSafeArea([21, 59, 0, 34], 1)).toEqual([59, 0, 34, 21]);
	});

	it('gives the lengthwise insets in game pixels', () => {
		expect(turnSafeArea([21, 59, 0, 34], 0.5)).toEqual([118, 0, 68, 21]);
	});
});

describe('raiseStage', () => {
	it('lifts along the vertical axis on a flat stage', () => {
		expect(raiseStage(100, undefined)).toBe('translateY(-100px)');
	});

	it('lifts along the game horizontal axis on a turned stage', () => {
		expect(raiseStage(100, TURN)).toBe('translateX(-100px)');
	});

	it('lifts the screen distance in a squashed stage', () => {
		expect(raiseStage(100, { across: 390, squash: 0.5 })).toBe('translateX(-200px)');
	});
});

describe('turnTouches', () => {
	it('keeps one object for one finger across the three lists', () => {
		const first = finger(1, 100, 200);
		const second = finger(2, 300, 400);
		const turned = turnTouches(
			{
				touches: [first, second],
				targetTouches: [first],
				changedTouches: [second]
			} as unknown as TouchEvent,
			TURN
		);
		expect(turned.targetTouches[0]).toBe(turned.touches[0]);
		expect(turned.changedTouches[0]).toBe(turned.touches[1]);
		expect(turned.touches[0]).not.toBe(turned.touches[1]);
		expect(turned.touches[0]).toEqual({
			identifier: 1,
			target: 'canvas',
			screenX: 101,
			screenY: 202,
			...point(200, 290)
		});
	});
});

describe('turnInput', () => {
	const flat = { left: 0, top: 0, right: 390, bottom: 844, width: 390, height: 844 };

	function setup(turn: typeof TURN | undefined) {
		const inherited = () => flat;
		const canvas = Object.create({
			getBoundingClientRect: inherited
		}) as HTMLCanvasElement;
		const listeners = new Map<string, (event: Event) => void>();
		const options: unknown[] = [];
		const view = {
			addEventListener: (type: string, listener: (event: Event) => void, given: unknown) => {
				listeners.set(type, listener);
				options.push(given);
			},
			removeEventListener: (type: string, listener: (event: Event) => void) => {
				if (listeners.get(type) === listener) listeners.delete(type);
			}
		} as unknown as EventTarget;
		const remove = turnInput(canvas, view, () => turn);
		const send = (event: object) => {
			listeners.get((event as Event).type)?.(event as Event);
			return event;
		};
		return { canvas, inherited, listeners, options, remove, send };
	}

	const mouse = (isTrusted = true) => ({ type: 'mousedown', isTrusted, ...point(100, 200) });

	it('listens early and passively to mouse and touch', () => {
		const { listeners, options } = setup(TURN);
		expect([...listeners.keys()]).toEqual([
			'mousedown',
			'mousemove',
			'mouseup',
			'touchstart',
			'touchmove',
			'touchend',
			'touchcancel'
		]);
		expect(options).toEqual(Array(7).fill({ capture: true, passive: true }));
	});

	it('leaves everything flat without a turn', () => {
		const { canvas, send } = setup(undefined);
		expect(canvas.getBoundingClientRect()).toBe(flat);
		expect(send(mouse())).toEqual(mouse());
		const touches = [finger(1, 100, 200)];
		expect(send(touchEvent('touchstart', touches))).toMatchObject({ touches });
	});

	it('turns the canvas rectangle and the coordinates', () => {
		const { canvas, send } = setup(TURN);
		expect(canvas.getBoundingClientRect()).toMatchObject({ width: 844, height: 390 });
		expect(send(mouse())).toMatchObject(point(200, 290));
		const sent = send(touchEvent('touchmove', [finger(1, 100, 200)])) as TouchEvent;
		expect(sent.touches[0]).toMatchObject(point(200, 290));
		expect(sent.changedTouches[0]).toBe(sent.touches[0]);
	});

	it('ignores untrusted events', () => {
		const { send } = setup(TURN);
		expect(send(mouse(false))).toEqual(mouse(false));
		const touches = [finger(1, 100, 200)];
		const sent = send(touchEvent('touchend', touches, false)) as TouchEvent;
		expect(sent.changedTouches[0]).toBe(touches[0]);
	});

	it('removes the listeners and the rectangle', () => {
		const { canvas, inherited, listeners, remove } = setup(TURN);
		remove();
		expect(listeners.size).toBe(0);
		expect(canvas.getBoundingClientRect).toBe(inherited);
	});
});
