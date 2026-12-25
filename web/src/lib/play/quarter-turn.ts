import type { SafeArea } from './safe-area';

export type Turn = { across: number; squash: number };

type Point = { clientX: number; clientY: number; pageX: number; pageY: number };

type Box = { left: number; top: number; right: number; width: number; height: number };

const MOUSE = ['mousedown', 'mousemove', 'mouseup'] as const;
const TOUCH = ['touchstart', 'touchmove', 'touchend', 'touchcancel'] as const;

export function turnTransform({ across, squash }: Turn): string {
	return `matrix(0, ${squash}, -1, 0, ${across}, 0)`;
}

export function raiseStage(lift: number, turn: Turn | undefined): string {
	return turn ? `translateX(-${lift / turn.squash}px)` : `translateY(-${lift}px)`;
}

export function turnPoint(point: Point, { across, squash }: Turn): Point {
	const clientX = point.clientY / squash;
	const clientY = across - point.clientX;
	return {
		clientX,
		clientY,
		pageX: clientX + point.pageX - point.clientX,
		pageY: clientY + point.pageY - point.clientY
	};
}

export function turnBox(box: Box, { across, squash }: Turn) {
	const x = box.top / squash;
	const y = across - box.right;
	const width = box.height / squash;
	const height = box.width;
	return { x, y, left: x, top: y, right: x + width, bottom: y + height, width, height };
}

export function turnSafeArea([left, top, right, bottom]: SafeArea, squash: number): SafeArea {
	return [top / squash, right, bottom / squash, left];
}

export function turnTouches(event: TouchEvent, turn: Turn) {
	const turned = new Map<number, Touch>();
	const turnList = (list: Iterable<Touch>) =>
		[...list].map((touch) => {
			const { identifier, target, screenX, screenY } = touch;
			const known = turned.get(identifier) ?? {
				identifier,
				target,
				screenX,
				screenY,
				...turnPoint(touch, turn)
			};
			turned.set(identifier, known as Touch);
			return known;
		});
	return {
		touches: turnList(event.touches),
		targetTouches: turnList(event.targetTouches),
		changedTouches: turnList(event.changedTouches)
	};
}

export function turnInput(
	canvas: HTMLCanvasElement,
	view: EventTarget,
	current: () => Turn | undefined
): () => void {
	const flat = canvas.getBoundingClientRect.bind(canvas);
	canvas.getBoundingClientRect = () => {
		const turn = current();
		return turn ? (turnBox(flat(), turn) as DOMRect) : flat();
	};
	const rewrite = <E extends Event>(read: (event: E, turn: Turn) => object) => {
		return (event: Event) => {
			const turn = current();
			if (!turn || !event.isTrusted) return;
			for (const [name, value] of Object.entries(read(event as E, turn))) {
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
