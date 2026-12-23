export interface TextField {
	x: number;
	y: number;
	width: number;
	height: number;
	label: string;
	value: string;
	maxLength: number;
}

export interface TextBridge {
	show(fields: TextField[]): void;
	hide(): void;
	read(): { focused: number; values: string[]; submitted: boolean } | null;
}

type Size = { width: number; height: number };

type Options = {
	canvas: HTMLCanvasElement;
	host: HTMLElement;
	document: Document;
	window: Window;
	create: () => HTMLInputElement;
};

const INPUT_CLASS =
	'absolute m-0 touch-auto border-0 bg-transparent p-0 text-base text-transparent caret-transparent outline-none select-text [-webkit-touch-callout:default]';

const ATTRIBUTES = {
	autocapitalize: 'off',
	autocomplete: 'off',
	autocorrect: 'off',
	spellcheck: 'false',
	enterkeyhint: 'done'
};

export function placement(field: TextField, canvas: Size, client: Size) {
	const horizontal = client.width / canvas.width;
	const vertical = client.height / canvas.height;
	return {
		left: field.x * horizontal,
		top: field.y * vertical,
		width: field.width * horizontal,
		height: field.height * vertical
	};
}

export function limitBytes(value: string, maxBytes: number): string {
	const encoder = new TextEncoder();
	let kept = '';
	let used = 0;
	for (const character of value) {
		used += encoder.encode(character).length;
		if (used > maxBytes) break;
		kept += character;
	}
	return kept;
}

export function liftFor(fieldBottom: number, viewportBottom: number): number {
	return Math.max(0, Math.ceil(fieldBottom - viewportBottom));
}

export function createTextBridge(options: Options): { bridge: TextBridge; remove: () => void } {
	const { canvas, host } = options;
	const page = options.document;
	const view = options.window;
	let inputs: HTMLInputElement[] = [];
	let limits: number[] = [];
	let submitted = false;
	let lift = 0;

	const focused = () => inputs.indexOf(page.activeElement as HTMLInputElement);

	const reveal = () => {
		const field = inputs[focused()];
		const viewport = view.visualViewport;
		const next =
			field && viewport
				? liftFor(field.getBoundingClientRect().bottom + lift, viewport.offsetTop + viewport.height)
				: 0;
		if (next === lift) return;
		lift = next;
		host.style.transform = lift ? `translateY(-${lift}px)` : '';
	};

	const release = () => {
		setTimeout(() => {
			reveal();
			const holder = page.activeElement;
			if (!holder || holder === page.body) canvas.focus({ preventScroll: true });
		});
	};

	const add = () => {
		const index = inputs.length;
		const input = options.create();
		input.type = 'text';
		input.className = INPUT_CLASS;
		for (const [name, value] of Object.entries(ATTRIBUTES)) input.setAttribute(name, value);
		input.addEventListener('input', () => {
			const kept = limitBytes(input.value, limits[index]);
			if (kept !== input.value) input.value = kept;
		});
		input.addEventListener('focus', reveal);
		input.addEventListener('blur', release);
		inputs.push(input);
		host.append(input);
	};

	const hide = () => {
		for (const input of inputs) {
			if (page.activeElement === input) input.blur();
			input.remove();
		}
		inputs = [];
		limits = [];
		submitted = false;
	};

	const show = (fields: TextField[]) => {
		if (fields.length !== inputs.length) {
			hide();
			fields.forEach(add);
		}
		limits = fields.map((field) => field.maxLength);
		fields.forEach((field, index) => {
			const input = inputs[index];
			const box = placement(field, canvas, {
				width: canvas.clientWidth,
				height: canvas.clientHeight
			});
			input.style.left = `${box.left}px`;
			input.style.top = `${box.top}px`;
			input.style.width = `${box.width}px`;
			input.style.height = `${box.height}px`;
			input.setAttribute('aria-label', field.label);
			if (page.activeElement !== input) input.value = field.value;
		});
		reveal();
	};

	const read = () => {
		if (inputs.length === 0) return null;
		const reply = {
			focused: focused(),
			values: inputs.map((input) => input.value),
			submitted
		};
		submitted = false;
		return reply;
	};

	const onKey = (event: KeyboardEvent) => {
		const target = event.target as HTMLInputElement | null;
		if (target?.tagName !== 'INPUT') return;
		event.stopImmediatePropagation();
		if (event.type !== 'keydown' || !inputs.includes(target)) return;
		const submits = event.key === 'Enter' && !event.isComposing && event.keyCode !== 229;
		if (!submits && event.key !== 'Escape') return;
		event.preventDefault();
		if (submits) submitted = true;
		target.blur();
	};

	const dismiss = (event: Event) => {
		if (inputs.includes(event.target as HTMLInputElement)) return;
		inputs[focused()]?.blur();
	};

	const keys = ['keydown', 'keypress', 'keyup'] as const;
	for (const type of keys) view.addEventListener(type, onKey, true);
	const touches = ['pointerdown', 'touchstart'] as const;
	for (const type of touches) view.addEventListener(type, dismiss, true);
	view.visualViewport?.addEventListener('resize', reveal);
	view.visualViewport?.addEventListener('scroll', reveal);

	return {
		bridge: { show, hide, read },
		remove: () => {
			hide();
			for (const type of keys) view.removeEventListener(type, onKey, true);
			for (const type of touches) view.removeEventListener(type, dismiss, true);
			view.visualViewport?.removeEventListener('resize', reveal);
			view.visualViewport?.removeEventListener('scroll', reveal);
		}
	};
}
