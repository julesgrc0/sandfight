import type { Browser } from 'playwright';
import { decode, GamePage, type Picture, type Size } from './game-frames';

export type Area = { x: number; y: number; width: number; height: number };
export type Sides = { left: number; top: number; right: number; bottom: number };
export type Screen = { size: Size; inset: Sides };
export type Target = { name: string; area: Area; point: { x: number; y: number }; idle: boolean };
export type Film = { before: Buffer; during: Buffer; after: Buffer; late: Buffer };
export type Mode = 'mission' | 'bataille';
export type Measure = {
	bouton: string;
	rectangle: Area;
	pixelsDansLeBouton: number;
	effetAttendu: string;
	effetMesure: number;
	auRepos: boolean;
	muet: boolean;
};

const MENU = { width: 844, height: 356 };
const BATTLE_MENU = { width: 844, height: 390 };
const BEFORE_HARD_GRENADE = {
	tutorial: {
		levels: [
			...['Rocket', 'Rifle', 'MachineGun', 'GrenadeLauncher', 'HomingMissile', 'XRay'].flatMap(
				(weapon) => ['Easy', 'Medium', 'Hard'].map((level) => [{ Weapon: weapon }, level])
			),
			[{ Weapon: 'Grenade' }, 'Easy'],
			[{ Weapon: 'Grenade' }, 'Medium']
		]
	}
};
const PATHS = {
	mission: [
		[420, 146],
		[420, 242],
		[162, 100],
		[755, 216]
	],
	bataille: [
		[420, 163],
		[420, 131],
		[421, 82],
		[605, 142],
		[605, 192],
		[748, 30]
	]
};
const SETTLE_FRAMES = 240;
const TURN_STRIDE = 60;
const TURN_LIMIT = 3600;
const HELD_FRAMES = 4;
const AFTER_FRAMES = 14;
const LATE_FRAMES = 24;
const SHOWN_PIXELS = 20;
const FIELD_PIXELS = 40;
const SPILL = 0.5;
const OWN_EFFECTS: Record<string, string> = {
	meche: 'le chiffre de la mèche change',
	'visee-fine': 'le bouton reste allumé'
};
const FIELD_EFFECTS: Record<string, string> = {
	saut: 'le soldat saute',
	salto: 'le soldat fait un salto',
	tir: 'le tir part',
	arme: 'le menu des armes s ouvre',
	chat: 'le menu des messages s ouvre',
	pause: 'la partie se met en pause',
	'pause-panneau': 'la partie se met en pause',
	indice: 'l indice s ouvre',
	'zoom-moins': 'la vue recule',
	'zoom-plus': 'la vue se rapproche',
	'croix-haut': 'la visée monte',
	'croix-bas': 'la visée descend',
	'croix-gauche': 'le soldat va à gauche',
	'croix-droite': 'le soldat va à droite'
};
const ARMS = [
	['croix-haut', 0.5, 1 / 6],
	['croix-bas', 0.5, 5 / 6],
	['croix-gauche', 1 / 6, 0.5],
	['croix-droite', 5 / 6, 0.5]
] as const;

export async function openButtons(
	browser: Browser,
	origin: string,
	mode: Mode,
	screen: Screen
): Promise<GamePage> {
	const menu = mode === 'mission' ? MENU : BATTLE_MENU;
	const page = await GamePage.open(browser, origin, {
		query: '',
		touch: true,
		pads: true,
		settings: mode === 'mission' ? BEFORE_HARD_GRENADE : undefined,
		viewport: menu
	});
	await page.step(60);
	for (const [x, y] of PATHS[mode]) await page.touch(x, y);
	await page.resize(screen.size);
	await page.inset(screen.inset);
	await page.step(SETTLE_FRAMES);
	if (mode === 'bataille') await reachTurn(page);
	return page;
}

async function reachTurn(page: GamePage) {
	for (let waited = 0; waited < TURN_LIMIT; waited += TURN_STRIDE) {
		if ((await page.pads()).some(({ name, idle }) => name === 'saut' && !idle)) return;
		await page.step(TURN_STRIDE);
	}
	throw new Error('le tour de jeu ne commence pas');
}

export async function targets(page: GamePage): Promise<Target[]> {
	const pads = await page.pads();
	return pads.flatMap(({ name, idle, ...area }) => {
		const at = (label: string, across: number, down: number) => ({
			name: label,
			idle,
			area,
			point: {
				x: Math.round(area.x + area.width * across),
				y: Math.round(area.y + area.height * down)
			}
		});
		if (name !== 'croix') return [at(name, 0.5, 0.5)];
		return ARMS.map(([label, across, down]) => at(label, across, down));
	});
}

export async function film(page: GamePage, point?: Target['point']): Promise<Film> {
	const before = (await page.picture('avant')).png;
	if (point) await page.fingers('touchStart', [point]);
	await page.step(HELD_FRAMES);
	const during = (await page.picture('pendant')).png;
	if (point) await page.lift();
	await page.step(AFTER_FRAMES);
	const after = (await page.picture('apres')).png;
	await page.step(LATE_FRAMES);
	const late = (await page.picture('tard')).png;
	return { before, during, after, late };
}

function within(area: Area, x: number, y: number): boolean {
	return x >= area.x && x < area.x + area.width && y >= area.y && y < area.y + area.height;
}

function changed(first: Picture, second: Picture, counted: (x: number, y: number) => boolean) {
	let found = 0;
	for (let y = 0; y < first.height; y++) {
		for (let x = 0; x < first.width; x++) {
			const at = (y * first.width + x) * 4;
			if (first.data.readUInt32BE(at) !== second.data.readUInt32BE(at) && counted(x, y)) {
				found += 1;
			}
		}
	}
	return found;
}

export function changedPixels(before: Buffer, after: Buffer, area: Area): number {
	return changed(decode(before), decode(after), (x, y) => within(area, x, y));
}

function spilled({ x, y, width, height }: Area): Area {
	return {
		x: x - width * (SPILL / 2),
		y: y - height * (SPILL / 2),
		width: width * (1 + SPILL),
		height: height * (1 + SPILL)
	};
}

export function measure(control: Film, pressed: Film, target: Target, all: Target[]): Measure {
	const shown = changedPixels(control.during, pressed.during, target.area);
	const own = OWN_EFFECTS[target.name];
	const buttons = all.map(({ area }) => spilled(area));
	const effect = own
		? changedPixels(control.late, pressed.late, target.area)
		: changed(decode(control.after), decode(pressed.after), (x, y) =>
				buttons.every((area) => !within(area, x, y))
			);
	const least = own ? SHOWN_PIXELS : FIELD_PIXELS;
	return {
		bouton: target.name,
		rectangle: target.area,
		pixelsDansLeBouton: shown,
		effetAttendu: target.idle
			? 'aucun, bouton au repos'
			: (own ?? FIELD_EFFECTS[target.name] ?? 'inconnu'),
		effetMesure: effect,
		auRepos: target.idle,
		muet: !target.idle && (shown < SHOWN_PIXELS || effect < least)
	};
}
