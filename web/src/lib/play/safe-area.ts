type Padding = Pick<
	CSSStyleDeclaration,
	'paddingLeft' | 'paddingTop' | 'paddingRight' | 'paddingBottom'
>;

export type SafeArea = [left: number, top: number, right: number, bottom: number];

const SIDES = ['left', 'top', 'right', 'bottom'] as const;

export const PROBE_STYLE = [
	'position:fixed',
	'visibility:hidden',
	'pointer-events:none',
	'width:0',
	'height:0',
	...SIDES.map(
		(side) => `padding-${side}:var(--sf-safe-${side},env(safe-area-inset-${side},0px))`
	)
].join(';');

function pixels(value: string): number {
	const parsed = Number.parseFloat(value);
	return Number.isFinite(parsed) && parsed > 0 ? parsed : 0;
}

export function safeSides(style: Padding): SafeArea {
	return [
		pixels(style.paddingLeft),
		pixels(style.paddingTop),
		pixels(style.paddingRight),
		pixels(style.paddingBottom)
	];
}

export function probeSafeArea(page: Document): { read: () => SafeArea; remove: () => void } {
	const probe = page.createElement('div');
	probe.style.cssText = PROBE_STYLE;
	page.body.appendChild(probe);
	const style = getComputedStyle(probe);
	return { read: () => safeSides(style), remove: () => probe.remove() };
}
