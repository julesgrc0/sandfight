type Release = (init: MouseEventInit) => Event;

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

	canvas.addEventListener('mousedown', press, true);
	view.addEventListener('mousemove', follow, true);
	view.addEventListener('mouseup', lift, true);
	view.addEventListener('blur', lose);

	return () => {
		canvas.removeEventListener('mousedown', press, true);
		view.removeEventListener('mousemove', follow, true);
		view.removeEventListener('mouseup', lift, true);
		view.removeEventListener('blur', lose);
	};
}
