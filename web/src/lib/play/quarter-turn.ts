import type { SafeArea } from './safe-area';

type Point = { clientX: number; clientY: number; pageX: number; pageY: number };

type Box = { left: number; top: number; right: number; width: number; height: number };

const MOUSE = ['mousedown', 'mousemove', 'mouseup'] as const;
const TOUCH = ['touchstart', 'touchmove', 'touchend', 'touchcancel'] as const;

export function turnTransform(across: number): string {
	return `matrix(0, 1, -1, 0, ${across}, 0)`;
}

export function turnPoint(point: Point, across: number): Point {
	const clientX = point.clientY;
	const clientY = across - point.clientX;
	return {
		clientX,
		clientY,
		pageX: clientX + point.pageX - point.clientX,
		pageY: clientY + point.pageY - point.clientY
	};
}

export function turnBox(box: Box, across: number) {
	const x = box.top;
	const y = across - box.right;
	const width = box.height;
	const height = box.width;
	return { x, y, left: x, top: y, right: x + width, bottom: y + height, width, height };
}

export function turnSafeArea([left, top, right, bottom]: SafeArea): SafeArea {
	return [top, right, bottom, left];
}

export function turnTouches(event: TouchEvent, across: number) {
	const turned = new Map<number, Touch>();
	const turn = (list: Iterable<Touch>) =>
		[...list].map((touch) => {
			const { identifier, target, screenX, screenY } = touch;
			const known = turned.get(identifier) ?? {
				identifier,
				target,
				screenX,
				screenY,
				...turnPoint(touch, across)
			};
			turned.set(identifier, known as Touch);
			return known;
		});
	return {
		touches: turn(event.touches),
		targetTouches: turn(event.targetTouches),
		changedTouches: turn(event.changedTouches)
	};
}

export function turnInput(
	canvas: HTMLCanvasElement,
	view: EventTarget,
	across: () => number | undefined
): () => void {
	const flat = canvas.getBoundingClientRect.bind(canvas);
	canvas.getBoundingClientRect = () => {
		const width = across();
		return width === undefined ? flat() : (turnBox(flat(), width) as DOMRect);
	};
	const rewrite = <E extends Event>(read: (event: E, width: number) => object) => {
		return (event: Event) => {
			const width = across();
			if (width === undefined || !event.isTrusted) return;
			for (const [name, value] of Object.entries(read(event as E, width))) {
				Object.defineProperty(event, name, { value });
			}
		};
	};
	const onMouse = rewrite<MouseEvent>(turnPoint);
	const onTouch = rewrite<TouchEvent>(turnTouches);
	const options = { capture: true, passive: true };
	for (const type of MOUSE) view.addEventListener(type, onMouse, options);
	for (const type of TOUCH) view.addEventListener(type, onTouch, options);
	return () => {
		for (const type of MOUSE) view.removeEventListener(type, onMouse, options);
		for (const type of TOUCH) view.removeEventListener(type, onTouch, options);
		Reflect.deleteProperty(canvas, 'getBoundingClientRect');
	};
}
