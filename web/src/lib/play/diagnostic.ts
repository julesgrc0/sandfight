import type { SafeArea } from './safe-area';

type Size = { width: number; height: number };

export type TouchMark = {
	left: number;
	top: number;
	x: number;
	y: number;
	target: string;
	onCanvas: boolean;
};

export type DiagnosticState = {
	window: Size;
	outer: Size;
	screen: Size;
	visual: Size & { scale: number };
	scroll: { x: number; y: number };
	container: Size;
	canvas: Size & { x: number; y: number };
	pixels: Size;
	insets: SafeArea;
	usable: SafeArea;
	covers: boolean;
	lost: boolean;
	band: { left: number; right: number };
	repairs: number;
	reloaded: boolean;
	touch: { x: number; y: number; target: string } | undefined;
	browser: string;
};

const TICK_STEP = 50;

export function diagnosticRequested(search: string): boolean {
	return new URLSearchParams(search).has('diag');
}

export function browserVersions(userAgent: string): string {
	const ios = /OS (\d+(?:_\d+)*) like Mac OS X/.exec(userAgent)?.[1].replaceAll('_', '.');
	const crios = /CriOS\/(\d+(?:\.\d+)*)/.exec(userAgent)?.[1];
	return `iOS ${ios ?? '?'} CriOS ${crios ?? '?'}`;
}

function size({ width, height }: Size): string {
	return `${Math.round(width)}x${Math.round(height)}`;
}

function point({ x, y }: { x: number; y: number }): string {
	return `${Math.round(x)},${Math.round(y)}`;
}

const yesNo = (value: boolean) => (value ? 'oui' : 'non');

export function diagnosticLines(state: DiagnosticState): string[] {
	return [
		`fenêtre ${size(state.window)}`,
		`fenêtre externe ${size(state.outer)}`,
		`écran ${size(state.screen)}`,
		`vue visible ${size(state.visual)} x ${Math.round(state.visual.scale * 100) / 100}`,
		`défilement ${point(state.scroll)}`,
		`conteneur ${size(state.container)}`,
		`canevas CSS ${size(state.canvas)} a ${point(state.canvas)}`,
		`canevas px ${size(state.pixels)}`,
		`marges ${state.insets.join(',')}`,
		`marges utiles ${state.usable.join(',')}`,
		`couvre ${yesNo(state.covers)}`,
		`îlot perdu ${yesNo(state.lost)}, réparations ${state.repairs}`,
		`bande ${state.band.left},${state.band.right}`,
		`recharge ${yesNo(state.reloaded)}`,
		`dernier toucher ${state.touch ? point(state.touch) : 'aucun'}`,
		`cible ${state.touch?.target ?? 'aucune'}`,
		`navigateur ${state.browser}`
	];
}

export function touchMark(
	touch: { clientX: number; clientY: number; pageX: number; pageY: number },
	target: { tagName?: string } | null
): TouchMark {
	const tag = target?.tagName ?? 'aucune';
	return {
		left: Math.round(touch.clientX),
		top: Math.round(touch.clientY),
		x: Math.round(touch.pageX),
		y: Math.round(touch.pageY),
		target: tag,
		onCanvas: tag === 'CANVAS'
	};
}

export function bottomTicks(width: number): number[] {
	return Array.from({ length: Math.floor(width / TICK_STEP) + 1 }, (_, index) => index * TICK_STEP);
}
