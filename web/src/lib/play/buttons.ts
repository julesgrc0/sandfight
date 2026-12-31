type Release = (init: MouseEventInit) => Event;

const capture = { capture: true };
const mouseRelease: Release = (init) => new MouseEvent('mouseup', init);

export function releaseLostButtons(
	canvas: EventTarget,
	view: EventTarget,
	release: Release = mouseRelease
): () => void {
	const held = new Set<number>();
	let pointer = { clientX: 0, clientY: 0 };

	const follow = (event: Event) => {
		const { clientX, clientY } = event as MouseEvent;
		pointer = { clientX, clientY };
	};

	const press = (event: Event) => {
		follow(event);
		held.add((event as MouseEvent).button);
	};

	const letGo = (button: number) => {
		held.delete(button);
		canvas.dispatchEvent(release({ button, ...pointer, bubbles: true, cancelable: true }));
	};

	const lift = (event: Event) => {
		follow(event);
		const { button } = event as MouseEvent;
		if (!held.has(button)) return;
		if (event.target === canvas) held.delete(button);
		else letGo(button);
	};

	const lose = () => [...held].forEach(letGo);

	canvas.addEventListener('mousedown', press, capture);
	view.addEventListener('mousemove', follow, capture);
	view.addEventListener('mouseup', lift, capture);
	view.addEventListener('blur', lose);

	return () => {
		canvas.removeEventListener('mousedown', press, capture);
		view.removeEventListener('mousemove', follow, capture);
		view.removeEventListener('mouseup', lift, capture);
		view.removeEventListener('blur', lose);
	};
}
