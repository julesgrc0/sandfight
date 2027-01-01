import { spawn } from 'node:child_process';
import { chromium, type CDPSession, type Page } from 'playwright';
import {
	changedPixels,
	film,
	measure,
	openButtons,
	targets,
	type Mode,
	type Screen
} from './button-presses';
import { decode, GamePage, type Pad } from './game-frames';

const origin = process.env.E2E_URL ?? 'http://localhost:4173';

const groups = [
	[desktopWheel, phoneKeyboard, phoneUpright, barsUpright, hiddenBarUpright, gamepad],
	[phoneLifts, padUpright, desktopRelease, desktop, nearlySquare],
	[
		diagnosticMode,
		arrival,
		arrivalMatch,
		phone,
		desktopFields,
		leftFullscreen,
		shrunkContainer,
		pinch,
		servedViewport,
		tutorial,
		vibrations,
		weaponSwap,
		briefTap,
		slowStart,
		lostCover,
		bandReloadsMatch,
		bandReloadsSetup,
		bandWaitsOffline,
		bandWithoutMarker,
		bandAtArrival,
		rotationWithoutBand,
		deadBand
	],
	[touchButtons]
];

function runGroup(number: number): Promise<{ code: number; output: string }> {
	const child = spawn(process.execPath, [process.argv[1], '--group', String(number)]);
	const chunks: Buffer[] = [];
	child.stdout.on('data', (chunk: Buffer) => chunks.push(chunk));
	child.stderr.on('data', (chunk: Buffer) => chunks.push(chunk));
	return new Promise((resolve) => {
		const finish = (code: number) => resolve({ code, output: Buffer.concat(chunks).toString() });
		child.on('error', (error) => {
			chunks.push(Buffer.from(`${error.message}\n`));
			finish(1);
		});
		child.on('close', (code) => finish(code ?? 1));
	});
}

async function runInParallel(): Promise<number> {
	const results = await Promise.all(groups.map((_, index) => runGroup(index + 1)));
	for (const [index, { code, output }] of results.entries()) {
		console.log(`== groupe ${index + 1} : code ${code}`);
		process.stdout.write(output);
	}
	return results.every(({ code }) => code === 0) ? 0 : 1;
}

function selection(args: string[]) {
	const scenarios = groups.flat();
	if (args.length === 0) return scenarios;
	if (args[0] === '--group') {
		const group = groups[Number(args[1]) - 1];
		if (!group) throw new Error(`groupe inconnu : ${args[1]}`);
		return group;
	}
	const unknown = args.filter((name) => !scenarios.some((scenario) => scenario.name === name));
	if (unknown.length > 0) throw new Error(`scenario inconnu : ${unknown.join(', ')}`);
	return scenarios.filter((scenario) => args.includes(scenario.name));
}

const args = process.argv.slice(2);
if (args[0] === '--parallel') process.exit(await runInParallel());
const selected = selection(args);

const browser = await chromium.launch({
	executablePath: process.env.CHROMIUM_PATH || undefined,
	args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader']
});

const failures: string[] = [];

function expect(label: string, ok: boolean, detail: unknown = '') {
	console.log(`${ok ? 'ok' : 'ECHEC'} ${label} ${JSON.stringify(detail)}`);
	if (!ok) failures.push(label);
}

const PORTRAIT = { width: 390, height: 844 };
const LANDSCAPE = { width: 844, height: 390 };
const NEARLY_SQUARE = { width: 600, height: 650 };
const WITH_BARS = { width: 390, height: 664 };
const BARS_GAME = { width: 996, height: 585 };
const BARS_SCALE = 2 / 3;
const TURNED_WITH_BARS = { width: 784, height: 331 };
const ISLAND_SCREEN = { width: 393, height: 852 };
const ISLAND_UPRIGHT = { width: 393, height: 671 };
const ISLAND_LOST = { width: 725, height: 331 };
const ISLAND_COVERED = { width: 784, height: 331 };
const ISLAND = { left: 59 };
const SETTLE_MS = 400;
const ISLAND_GAP = 59;
const ISLAND_BOTTOM = 20;
const LATE_INSETS_MS = 400;
const BAND_LOST = { width: 725, height: 331 };
const BAND_INSETS = { left: ISLAND_GAP, bottom: ISLAND_BOTTOM };
const RELOAD_QUIET_MS = 3000;
const ASK = 'Tournez votre appareil';
const LOADING = 'Chargement';

type Probe = Window & {
	__marker?: boolean;
	__refused?: number;
	__widths?: number;
	__fields?: { value: string }[];
	__keys?: number;
	__resizes?: number;
	__moves?: boolean[];
	__lifted?: string[];
	__viewport?: number[];
	__buzzes?: number[];
	__padReads?: number;
	__pad?: {
		buttons: { pressed: boolean; touched: boolean; value: number }[];
		timestamp: number;
	};
	__plugged?: boolean;
	__turnedAt?: number;
	__metas?: { at: number; cover: boolean }[];
};

type Area = { x: number; y: number; width: number; height: number };

const shots = process.env.E2E_SHOTS;
const PHONE_PATH_TO_JOIN = [
	[420, 163],
	[420, 195],
	[420, 227]
];
const CODE_FIELD = { x: 422, y: 131 };
const NAME_FIELD = { x: 422, y: 219 };
const PHONE_BACK = { x: 522, y: 327 };
const BACKGROUND = { x: 60, y: 200 };
const CODE_TEXT_AREA = { x: 230, y: 111, width: 384, height: 40 };
const PHONE_PATH_TO_HOST = [
	[420, 163],
	[420, 195],
	[420, 163]
];
const SETUP_CHOICES_AREA = { x: 0, y: 60, width: 844, height: 160 };
const PHONE_PATH_TO_MATCH = [
	[420, 163],
	[420, 131],
	[421, 82],
	[605, 142],
	[605, 192],
	[748, 30]
];
const PHONE_EMPTY = [420, 300];
const PHONE_PLAY = { x: 422, y: 163 };
const PHONE_PLAY_AREA = { x: 240, y: 166, width: 360, height: 20 };
const SLOW_RATE = 6;
const MAX_ANIMATION_STEP_MS = 100;
const LEAST_FRAMES = 2;
const DRAWING_PATIENCE_MS = 60_000;
const LIT = 100;
const DPAD_AREA = { x: 28, y: 166, width: 132, height: 134 };
const DPAD_UP = { x: 94, y: 188 };
const JUMP = { x: 787, y: 296 };
const JUMP_AREA = { x: 763, y: 272, width: 48, height: 48 };
const ARM = { x: 743, y: 252 };
const ARM_AREA = { x: 709, y: 218, width: 68, height: 68 };
const BARS_PATH_TO_JOIN = [
	[496, 260],
	[496, 292],
	[496, 324]
];
const BARS_CODE_FIELD = { x: 498, y: 208 };
const NOTCH = { left: 59, top: 0, right: 0, bottom: 21 };
const NOTCHED_DPAD_AREA = {
	...DPAD_AREA,
	x: DPAD_AREA.x + NOTCH.left,
	y: DPAD_AREA.y - NOTCH.bottom
};
const NOTCHED_DPAD_UP = { x: DPAD_UP.x + NOTCH.left, y: DPAD_UP.y - NOTCH.bottom };
const UPRIGHT_NOTCH = { left: 21, top: 59, right: 0, bottom: 0 };
const DESKTOP_PATH_TO_JOIN = [
	[640, 343],
	[640, 375],
	[640, 393]
];
const DESKTOP_CODE_FIELD = { x: 640, y: 310 };
const DESKTOP_TEXT_AREA = { x: 448, y: 296, width: 384, height: 28 };
const LINK = 'https://sandfight.example/play#join=K7Q2PX';
type NamedClick = { name: string; x: number; y: number };

const CLICK_SHARE = 0.05;
const DESKTOP_PATH_TO_LESSON: NamedClick[] = [
	{ name: 'Jouer', x: 480, y: 283 },
	{ name: 'Tutoriel', x: 480, y: 358 },
	{ name: 'onglet Bac à sable', x: 858, y: 84 },
	{ name: 'leçon Terre', x: 700, y: 236 }
];
const LESSON_VIEWPORT = { width: 960, height: 600 };
const TERRAIN_AREA = { x: 490, y: 230, width: 370, height: 250 };
const DRAG_FROM = { x: 910, y: 350 };
const MENU_PANEL = { x: 440, y: 230, width: 400, height: 260 };
const PAD_CROSS = 0;
const PAD_DOWN = 13;
const DRAG_TO = { x: 910, y: 250 };
const OUTSIDE = { x: 930, y: 560 };
const MOVE_AFTER = { x: 910, y: 300 };
const PATH_TO_TUTORIAL: NamedClick[] = [
	{ name: 'Jouer', x: 640, y: 343 },
	{ name: 'Tutoriel', x: 640, y: 418 }
];
const ROCKET_MISSION: NamedClick = { name: 'Roquette Facile', x: 380, y: 280 };
const MISSION_PANEL_AREA = { x: 384, y: 6, width: 510, height: 64 };
const BUILDINGS_TAB: NamedClick = { name: 'onglet Bâtiments', x: 877, y: 82 };
const TURRET_HARD: NamedClick = { name: 'Tourelle Difficile', x: 567, y: 192 };
const GAUGE_AREA = { x: 96, y: 636, width: 124, height: 16 };
const PAD_GAUGE_AREA = { x: 96, y: 380, width: 124, height: 16 };
const PAD_WEAPON = { x: 1092, y: 465 };
const PAD_FIRE = { x: 1092, y: 628 };
const DARK = 70;
const GAUGE_ABSENT = 100;
const GAUGE_SHOWN = 600;
const TURRET_PASSED = {
	tutorial: {
		levels: [
			[{ Weapon: 'Turret' }, 'Easy'],
			[{ Weapon: 'Turret' }, 'Medium']
		]
	}
};

async function settled(page: Page, ms: number) {
	const frames = Math.max(LEAST_FRAMES, Math.ceil(ms / MAX_ANIMATION_STEP_MS));
	const drawn = await page.evaluate(
		([delay, wanted, patience]) =>
			new Promise<boolean>((resolve) => {
				const start = performance.now();
				let left = wanted;
				const giveUp = setTimeout(() => resolve(false), patience);
				const next = () => {
					left -= 1;
					if (left > 0 || performance.now() - start < delay) {
						requestAnimationFrame(next);
						return;
					}
					clearTimeout(giveUp);
					resolve(true);
				};
				requestAnimationFrame(next);
			}),
		[ms, frames, DRAWING_PATIENCE_MS]
	);
	if (!drawn) {
		throw new Error(
			`le jeu ne dessine plus : ${frames} images attendues en ${DRAWING_PATIENCE_MS / 1000} s`
		);
	}
}

async function resize(page: Page, size: { width: number; height: number }) {
	await page.evaluate(async () => {
		if (document.fullscreenElement) await document.exitFullscreen();
	});
	await page.waitForFunction(() => document.fullscreenElement === null);
	await page.setViewportSize(size);
}

async function shows(page: Page, text: string): Promise<boolean> {
	return (await page.getByText(text).count()) > 0;
}

async function canvasSize(page: Page): Promise<number[]> {
	return page.evaluate(() => {
		const canvas = document.querySelector<HTMLCanvasElement>('#canvas')!;
		return [canvas.width, canvas.height];
	});
}

async function waitForCanvas(page: Page, width: number, height: number) {
	await page
		.waitForFunction(
			([w, h]) => {
				const canvas = document.querySelector<HTMLCanvasElement>('#canvas');
				return canvas?.width === w && canvas.height === h;
			},
			[width, height],
			{ timeout: 30000 }
		)
		.catch(() => {});
}

function uprightPoint({ x, y }: { x: number; y: number }) {
	return { x: PORTRAIT.width - y, y: x };
}

function uprightArea({ x, y, width, height }: Area): Area {
	return { x: PORTRAIT.width - y - height, y: x, width: height, height: width };
}

async function turned(page: Page): Promise<boolean> {
	return page.evaluate(() => {
		const frame = document.querySelector('#canvas')!.parentElement!.parentElement!;
		return getComputedStyle(frame).transform !== 'none';
	});
}

async function waitTurned(page: Page, wanted: boolean): Promise<boolean> {
	return page
		.waitForFunction(
			(value) => {
				const frame = document.querySelector('#canvas')!.parentElement!.parentElement!;
				return (getComputedStyle(frame).transform !== 'none') === value;
			},
			wanted,
			{ timeout: 10000 }
		)
		.then(() => true)
		.catch(() => false);
}

async function capture(page: Page, name: string) {
	if (shots) await page.screenshot({ path: `${shots}/${name}.png` });
}

async function rotate(page: Page, label: string) {
	await page.evaluate(() => {
		(window as Probe).__widths = 0;
	});
	const start = Date.now();
	await resize(page, LANDSCAPE);
	const flat = await waitTurned(page, false);
	expect(`${label}: scene a plat`, flat, Date.now() - start);
	await settled(page, 700);
	await waitForCanvas(page, 844, 390);
	const size = await canvasSize(page);
	expect(`${label}: canevas 844x390`, size[0] === 844 && size[1] === 390, size);
	const state = await page.evaluate(() => ({
		navigations: performance.getEntriesByType('navigation').length,
		marker: (window as Probe).__marker === true,
		widths: (window as Probe).__widths ?? -1
	}));
	expect(`${label}: aucun rechargement`, state.navigations === 1 && state.marker, state);
	expect(`${label}: au plus un changement de largeur`, state.widths <= 1, state.widths);
}

async function phone() {
	const context = await browser.newContext({
		locale: 'fr-FR',
		viewport: PORTRAIT,
		deviceScaleFactor: 3,
		hasTouch: true,
		isMobile: true,
		serviceWorkers: 'block'
	});
	const page = await context.newPage();
	let release = () => {};
	const held = new Promise<void>((done) => {
		release = done;
	});
	await page.route('**/game/sandfight.wasm', async (route) => {
		await held;
		await route.continue();
	});
	await page.goto(`${origin}/play`);
	await page.waitForSelector('script[data-sandfight]', { state: 'attached' });
	await page.waitForTimeout(300);
	expect('portrait: chargement visible d abord', await shows(page, LOADING));
	expect('portrait: scene tournee pendant le chargement', await turned(page));
	expect('portrait: pas de demande pendant le chargement', !(await shows(page, ASK)));
	await capture(page, 'portrait-chargement');
	release();
	await page.waitForFunction(() => document.querySelector('progress') === null, null, {
		timeout: 90000
	});
	expect('portrait: chargement parti', !(await shows(page, LOADING)));
	expect('portrait: pas de demande apres le chargement', !(await shows(page, ASK)));
	await waitForCanvas(page, 844, 390);
	const size = await canvasSize(page);
	expect('portrait: canevas en 844x390', size[0] === 844 && size[1] === 390, size);
	expect('portrait: scene tournee', await turned(page));
	await settled(page, 1500);
	await capture(page, 'portrait-menu');
	await page.evaluate(() => {
		(window as Probe).__marker = true;
		new MutationObserver((records) => {
			(window as Probe).__widths = ((window as Probe).__widths ?? 0) + records.length;
		}).observe(document.querySelector('#canvas')!, { attributeFilter: ['width'] });
	});

	await rotate(page, 'rotation');
	await resize(page, PORTRAIT);
	expect('retour en portrait: scene tournee', await waitTurned(page, true));
	await settled(page, 700);
	const upright = await canvasSize(page);
	expect('retour en portrait: canevas garde', upright[0] === 844 && upright[1] === 390, upright);
	await rotate(page, 'seconde rotation');

	await resize(page, LANDSCAPE);
	await settled(page, 700);
	await page.evaluate(() => {
		const field = document.createElement('input');
		field.id = 'e2e-field';
		field.style.cssText = 'position:fixed;top:0;left:0';
		document.body.appendChild(field);
		field.focus();
	});
	for (const height of [200, 300]) {
		await resize(page, { width: LANDSCAPE.width, height });
		await settled(page, 700);
		const typing = await canvasSize(page);
		expect(`saisie ${height}: canevas inchange`, typing[0] === 844 && typing[1] === 390, typing);
		expect(`saisie ${height}: champ toujours actif`, (await activeId(page)) === 'e2e-field');
		expect(`saisie ${height}: scene a plat`, !(await turned(page)));
	}
	await resize(page, { width: LANDSCAPE.width, height: 420 });
	await waitForCanvas(page, 844, 420);
	const restored = await canvasSize(page);
	expect('clavier ferme sans perdre le focus: la page mesure', restored[1] === 420, restored);
	await resize(page, LANDSCAPE);
	await focusProbeField(page, false);
	await focusProbeField(page, true);
	await waitForCanvas(page, 844, 390);

	await resize(page, PORTRAIT);
	expect('rotation champ actif vers portrait: scene tournee', await waitTurned(page, true));
	expect('rotation champ actif vers portrait: pas de demande', !(await shows(page, ASK)));
	expect('rotation champ actif vers portrait: champ quitte', (await activeId(page)) !== 'e2e-field');
	await focusProbeField(page, true);
	await rotate(page, 'rotation champ actif vers paysage');
	expect('rotation champ actif vers paysage: champ quitte', (await activeId(page)) !== 'e2e-field');
	await context.close();
}

async function activeId(page: Page): Promise<string> {
	return page.evaluate(() => document.activeElement?.id ?? '');
}

async function focusProbeField(page: Page, focused: boolean) {
	await page.evaluate((focus) => {
		const field = document.querySelector<HTMLElement>('#e2e-field')!;
		if (focus) field.focus();
		else field.blur();
	}, focused);
	await settled(page, 300);
}

async function nearlySquare() {
	const context = await browser.newContext({
		locale: 'fr-FR',
		viewport: NEARLY_SQUARE,
		hasTouch: true,
		isMobile: true,
		serviceWorkers: 'block'
	});
	const page = await context.newPage();
	await page.goto(`${origin}/play`);
	await page.waitForFunction(() => document.querySelector('progress') === null, null, {
		timeout: 90000
	});
	await waitForCanvas(page, 600, 650);
	const size = await canvasSize(page);
	expect('presque carre: canevas 600x650', size[0] === 600 && size[1] === 650, size);
	expect('presque carre: scene a plat', !(await turned(page)));
	await context.close();
}

async function greyEdgePixels(page: Page): Promise<number> {
	const shot = (await page.screenshot()).toString('base64');
	return page.evaluate(async (data) => {
		const image = new Image();
		image.src = `data:image/png;base64,${data}`;
		await image.decode();
		const copy = document.createElement('canvas');
		copy.width = image.width;
		copy.height = image.height;
		const context = copy.getContext('2d')!;
		context.drawImage(image, 0, 0);
		const edges = [
			[0, 0, copy.width, 1],
			[0, copy.height - 1, copy.width, 1],
			[0, 0, 1, copy.height],
			[copy.width - 1, 0, 1, copy.height]
		];
		let grey = 0;
		for (const [x, y, width, height] of edges) {
			const pixels = context.getImageData(x, y, width, height).data;
			for (let i = 0; i < pixels.length; i += 4) {
				if (pixels[i] === 238 && pixels[i + 1] === 238 && pixels[i + 2] === 238) grey += 1;
			}
		}
		return grey;
	}, shot);
}

async function desktop() {
	const context = await browser.newContext({
		locale: 'fr-FR',
		viewport: { width: 1280, height: 720 },
		serviceWorkers: 'block'
	});
	const page = await context.newPage();
	await page.goto(`${origin}/play`);
	await page.waitForFunction(() => document.querySelector('progress') === null, null, {
		timeout: 90000
	});
	for (const [width, height] of [
		[1280, 720],
		[1500, 801]
	]) {
		await resize(page, { width, height });
		await waitForCanvas(page, width, height);
		await settled(page, 700);
		const size = await canvasSize(page);
		expect(`bureau ${width}x${height}: canevas`, size[0] === width && size[1] === height, size);
		const grey = await greyEdgePixels(page);
		expect(`bureau ${width}x${height}: bords sans gris`, grey === 0, grey);
	}
	await context.close();
}

async function differingPixels(page: Page, before: Buffer, after: Buffer): Promise<number> {
	return page.evaluate(
		async (encoded) => {
			const [first, second] = await Promise.all(
				encoded.map(async (data) => {
					const image = new Image();
					image.src = `data:image/png;base64,${data}`;
					await image.decode();
					const copy = document.createElement('canvas');
					copy.width = image.width;
					copy.height = image.height;
					const context = copy.getContext('2d')!;
					context.drawImage(image, 0, 0);
					return context.getImageData(0, 0, copy.width, copy.height).data;
				})
			);
			let changed = 0;
			for (let i = 0; i < first.length; i += 4) {
				if (first[i] !== second[i] || first[i + 1] !== second[i + 1]) changed += 1;
			}
			return changed;
		},
		[before.toString('base64'), after.toString('base64')]
	);
}

async function followPath(page: Page, path: NamedClick[]) {
	const { width, height } = page.viewportSize()!;
	let before = await page.screenshot();
	for (const { name, x, y } of path) {
		await click(page, x, y);
		const after = await page.screenshot();
		const share = (await differingPixels(page, before, after)) / (width * height);
		if (share <= CLICK_SHARE) {
			throw new Error(`clic "${name}" (${x}, ${y}) : l'écran n'a pas changé`);
		}
		before = after;
	}
}

async function touch(page: Page, session: CDPSession, x: number, y: number) {
	await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
	await settled(page, 150);
	await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
	await settled(page, 900);
}

function fakeGamepad(plugged: boolean) {
	const buttons = Array.from({ length: 17 }, () => ({ pressed: false, touched: false, value: 0 }));
	const pad = {
		id: 'manette e2e',
		index: 0,
		connected: true,
		mapping: 'standard',
		axes: [0, 0, 0, 0],
		buttons,
		timestamp: 0
	};
	const probe = window as Probe;
	probe.__padReads = 0;
	probe.__pad = pad;
	probe.__plugged = plugged;
	navigator.getGamepads = () => {
		probe.__padReads = (probe.__padReads ?? 0) + 1;
		return [probe.__plugged ? (pad as unknown as Gamepad) : null];
	};
}

async function plugGamepad(page: Page, plugged: boolean) {
	await page.evaluate((connected) => {
		const probe = window as Probe;
		probe.__plugged = connected;
		const event = new Event(connected ? 'gamepadconnected' : 'gamepaddisconnected');
		Object.defineProperty(event, 'gamepad', { value: probe.__pad });
		window.dispatchEvent(event);
	}, plugged);
	await settled(page, 500);
}

async function padButton(page: Page, index: number, pressed: boolean) {
	await page.evaluate(
		([button, down]) => {
			const pad = (window as Probe).__pad!;
			const value = down ? 1 : 0;
			pad.buttons[Number(button)] = { pressed: Boolean(down), touched: Boolean(down), value };
			pad.timestamp += 1;
		},
		[index, pressed ? 1 : 0]
	);
	await settled(page, pressed ? 200 : 900);
}

async function padReadsOver(page: Page, frames: number): Promise<number> {
	return page.evaluate(async (count) => {
		const probe = window as Probe;
		const before = probe.__padReads ?? 0;
		for (let frame = 0; frame < count; frame += 1) {
			await new Promise((resolve) => requestAnimationFrame(resolve));
		}
		return (probe.__padReads ?? 0) - before;
	}, frames);
}

async function gamepad() {
	for (const already of [false, true]) {
		const label = already ? 'manette deja branchee' : 'manette';
		const context = await browser.newContext({
			locale: 'fr-FR',
			viewport: { width: 1280, height: 720 },
			serviceWorkers: 'block'
		});
		await context.addInitScript(fakeGamepad, already);
		const page = await context.newPage();
		const errors: string[] = [];
		page.on('pageerror', (error) => errors.push(error.message));
		await loaded(page);
		if (!already) {
			await padReadsOver(page, 60);
			const idle = await page.evaluate(() => (window as Probe).__padReads ?? 0);
			expect(`${label}: sans manette, 2 lectures au plus`, idle <= 2, idle);
		}
		const panel = () => page.screenshot({ clip: MENU_PANEL });
		const menu = await panel();
		await plugGamepad(page, true);
		for (let press = 0; press < 2; press += 1) {
			await padButton(page, PAD_CROSS, true);
			await padButton(page, PAD_CROSS, false);
		}
		const opened = await differingPixels(page, menu, await panel());
		expect(`${label}: Croix change l'ecran du menu`, opened > 5000, opened);
		const rest = await panel();
		await padButton(page, PAD_DOWN, true);
		const moved = await differingPixels(page, rest, await panel());
		expect(`${label}: la croix directionnelle deplace le choix`, moved > 1000, moved);
		await plugGamepad(page, false);
		const reads = await padReadsOver(page, 60);
		expect(`${label}: debranchee, plus de lecture`, reads === 0, reads);
		const released = await panel();
		await settled(page, 900);
		const repeated = await differingPixels(page, released, await panel());
		expect(`${label}: debranchee, aucune touche tenue`, repeated === 0, repeated);
		expect(`${label}: aucune erreur de page`, errors.length === 0, errors);
		await context.close();
	}
}

const TOOLBAR_GAME = { width: 784, height: 331 };
const TOOLBAR_NARROW = { width: 725, height: 331 };
const TOOLBAR_UPRIGHT = { width: 393, height: 852 };
const SHORT_PHONE = { width: 844, height: 356 };
const TOOLBAR_PAGE_UPRIGHT = { width: 393, height: 671 };
const UPRIGHT_GAME = { width: 1007, height: 590 };
const UPRIGHT_PADS = [
	{ name: 'Saut', x: 921, y: 448 },
	{ name: 'Salto', x: 787, y: 448 }
];
const TOOLBAR_INSETS = {
	left: ISLAND_GAP,
	top: 0,
	right: 0,
	bottom: ISLAND_BOTTOM
};
const DEAD_FROM = TOOLBAR_GAME.width - ISLAND_GAP;
const PRESSED = 600;
const UNDER_THE_ROOF = [
	[420, 146],
	[420, 242],
	[162, 100],
	[755, 216]
];
const MATCH_TAPS = [
	[420, 163],
	[420, 131],
	[421, 82],
	[605, 142],
	[605, 192],
	[748, 30]
];
const WEAPON_BUTTON = [742, 252];
const GRENADE_SLOT = [344, 155];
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

type Pad = {
	name: string;
	from: 'left' | 'right' | 'middle';
	dx: number;
	y: number;
	least?: number;
	again?: boolean;
	whole?: boolean;
	frames?: number;
};

const BATTLE_PADS: Pad[] = [
	{ name: 'Saut', from: 'right', dx: 48, y: 237 },
	{ name: 'Salto', from: 'right', dx: 116, y: 237 },
	{ name: 'meche', from: 'right', dx: 55, y: 76 },
	{ name: 'arme', from: 'right', dx: 81, y: 201, whole: true, frames: 40 },
	{ name: 'Tir', from: 'right', dx: 81, y: 272 },
	{ name: 'pause', from: 'middle', dx: 0, y: 39 }
];

const MISSION_PADS: Pad[] = [
	{ name: 'Saut', from: 'right', dx: 48, y: 237 },
	{ name: 'Salto', from: 'right', dx: 116, y: 237 },
	{ name: 'meche', from: 'right', dx: 55, y: 55 },
	{ name: 'arme', from: 'right', dx: 81, y: 201, whole: true, frames: 40 },
	{ name: 'ampoule', from: 'middle', dx: 156, y: 25, least: 200, again: true },
	{ name: 'Tir', from: 'right', dx: 81, y: 272, whole: true },
	{ name: 'pause', from: 'middle', dx: 190, y: 25, least: 200 }
];

async function toolbarSurface(page: Page) {
	await page.addInitScript(({ width, height }) => {
		Object.defineProperties(window.screen, {
			width: { get: () => width },
			height: { get: () => height }
		});
	}, TOOLBAR_UPRIGHT);
	await page.addInitScript(
		({ insets, wide, narrow, deadFrom }) => {
			const apply = () => {
				const held = window.innerWidth === wide || window.innerWidth === narrow;
				for (const [side, value] of Object.entries(insets)) {
					const name = `--sf-safe-${side}`;
					if (held) document.documentElement.style.setProperty(name, `${value}px`);
					else document.documentElement.style.removeProperty(name);
				}
				document.querySelector('[data-dead-band]')?.remove();
				if (window.innerWidth !== wide) return;
				const band = document.createElement('div');
				band.dataset.deadBand = '';
				band.style.cssText = `position:fixed;top:0;bottom:0;right:0;left:${deadFrom}px;z-index:2147483647;touch-action:none`;
				document.body.appendChild(band);
			};
			document.addEventListener('DOMContentLoaded', apply);
			window.addEventListener('resize', apply);
		},
		{
			insets: TOOLBAR_INSETS,
			wide: TOOLBAR_GAME.width,
			narrow: TOOLBAR_NARROW.width,
			deadFrom: DEAD_FROM
		}
	);
}

function toolbarPoint({ from, dx, y }: Pad, rightInset: number) {
	const left = ISLAND_GAP;
	const right = TOOLBAR_GAME.width - rightInset;
	const x = from === 'left' ? left + dx : from === 'right' ? right - dx : (left + right) / 2 + dx;
	return { x: Math.round(x), y };
}

async function answers(page: GamePage, context: string, pads: Pad[]) {
	const [, , rightInset] = await page.safeArea();
	for (const pad of pads) {
		const { x, y } = toolbarPoint(pad, rightInset);
		const area = pad.whole
			? { x: x - 35, y: y - 35, width: 70, height: 70 }
			: { x: x - 20, y: Math.max(0, y - 14), width: 40, height: 28 };
		const before = await page.picture(`${context}-${pad.name}-avant`);
		await page.hold(x, y, pad.frames ?? 6);
		const during = await page.picture(`${context}-${pad.name}`);
		if (shots) await Bun.write(`${shots}/${context}-${pad.name}.png`, during.png);
		await page.release();
		if (pad.again) {
			await page.hold(x, y, 6);
			await page.release();
		}
		const changed = changedPixels(before.png, during.png, area);
		expect(
			`bande morte (${context}): ${pad.name} repond`,
			changed > (pad.least ?? PRESSED),
			changed
		);
	}
}

function changedPixels(before: Buffer, after: Buffer, area: Area): number {
	const first = decode(before);
	const second = decode(after);
	let found = 0;
	for (let y = area.y; y < area.y + area.height; y++) {
		for (let x = area.x; x < area.x + area.width; x++) {
			const at = (y * first.width + x) * 4;
			if (first.data.readUInt32BE(at) !== second.data.readUInt32BE(at)) found += 1;
		}
	}
	return found;
}

async function toolbarPage(viewport: { width: number; height: number }, path: number[][]) {
	const page = await GamePage.open(browser, origin, {
		query: '',
		touch: true,
		settings: BEFORE_HARD_GRENADE,
		viewport,
		density: 3,
		prepare: toolbarSurface
	});
	await page.step(60);
	for (const [x, y] of path) await page.touch(x, y);
	return page;
}

async function missionUnderToolbar(context: string, reload: boolean) {
	const page = await toolbarPage(SHORT_PHONE, UNDER_THE_ROOF);
	if (reload) {
		await page.turn(TOOLBAR_UPRIGHT, 60);
		await page.reloadedBy(TOOLBAR_NARROW);
	}
	await page.turn(TOOLBAR_GAME, 240);
	await answers(page, context, MISSION_PADS);
	await page.close();
}

async function matchUnderToolbar() {
	const page = await toolbarPage(LANDSCAPE, MATCH_TAPS);
	await page.step(600);
	for (const [x, y] of [WEAPON_BUTTON, GRENADE_SLOT]) await page.touch(x, y);
	await page.turn(TOOLBAR_GAME, 60);
	await answers(page, 'bataille', BATTLE_PADS);
	await page.close();
}

async function uprightUnderToolbar() {
	const page = await toolbarPage(SHORT_PHONE, UNDER_THE_ROOF);
	await page.turn(TOOLBAR_PAGE_UPRIGHT, 240);
	const handed = await page.safeArea();
	expect(
		'bande morte (portrait): marges inchangees',
		handed.every((side) => side === 0),
		handed
	);
	const scale = TOOLBAR_PAGE_UPRIGHT.height / UPRIGHT_GAME.width;
	for (const { name, x, y } of UPRIGHT_PADS) {
		const area = { x: x - 20, y: y - 14, width: 40, height: 28 };
		const before = await page.picture(`portrait-${name}-avant`);
		await page.hold(TOOLBAR_PAGE_UPRIGHT.width - y * scale, x * scale, 6);
		const during = await page.picture(`portrait-${name}`);
		if (shots) await Bun.write(`${shots}/portrait-${name}.png`, during.png);
		await page.release();
		const changed = changedPixels(before.png, during.png, area);
		expect(`bande morte (portrait): ${name} repond a sa place`, changed > PRESSED, changed);
	}
	await page.close();
}

async function deadBand() {
	await uprightUnderToolbar();
	await missionUnderToolbar('mission', false);
	await missionUnderToolbar('apres rechargement', true);
	await matchUnderToolbar();
}

async function loaded(page: Page, path = '/play') {
	await page.goto(`${origin}${path}`);
	await page.waitForFunction(() => document.querySelector('progress') === null, null, {
		timeout: 90000
	});
	await settled(page, 1500);
}

async function click(page: Page, x: number, y: number) {
	await page.mouse.move(x, y);
	await settled(page, 200);
	await page.mouse.down();
	await settled(page, 150);
	await page.mouse.up();
	await settled(page, 900);
}

async function inputCount(page: Page): Promise<number> {
	return page.locator('input').count();
}

async function focusedLabel(page: Page): Promise<string> {
	return page.evaluate(() => {
		const active = document.activeElement;
		return active?.tagName === 'INPUT' ? (active.getAttribute('aria-label') ?? '') : '';
	});
}

async function gameValue(page: Page, index: number, wanted: string): Promise<string> {
	await page
		.waitForFunction(
			([at, value]) => (window as Probe).__fields?.[Number(at)]?.value === value,
			[String(index), wanted],
			{ timeout: 5000 }
		)
		.catch(() => {});
	return page.evaluate((at) => (window as Probe).__fields?.[at]?.value ?? '', index);
}

async function phoneKeyboard() {
	const context = await browser.newContext({
		locale: 'fr-FR',
		viewport: LANDSCAPE,
		hasTouch: true,
		isMobile: true,
		serviceWorkers: 'block',
		permissions: ['clipboard-read', 'clipboard-write']
	});
	const page = await context.newPage();
	const session = await context.newCDPSession(page);
	await loaded(page);
	await page.evaluate(() => {
		const probe = window as Probe;
		probe.__keys = 0;
		window.addEventListener('keydown', () => (probe.__keys = (probe.__keys ?? 0) + 1), true);
		const bridge = window.sandfightText!;
		const show = bridge.show;
		bridge.show = (fields) => {
			probe.__fields = fields;
			show(fields);
		};
	});
	for (const [x, y] of PHONE_PATH_TO_JOIN) await touch(page, session, x, y);
	const fullscreen = await page.evaluate(() => document.fullscreenElement !== null);
	expect('telephone: le premier toucher passe en plein ecran', fullscreen);
	expect('telephone: deux champs sur Rejoindre', (await inputCount(page)) === 2);

	await touch(page, session, CODE_FIELD.x, CODE_FIELD.y);
	const label = await focusedLabel(page);
	expect('telephone: le toucher donne le focus au champ', label === 'Code ou lien', label);
	const empty = await page.screenshot({ clip: CODE_TEXT_AREA });
	if (shots) await page.screenshot({ path: `${shots}/clavier-avant.png` });
	await page.keyboard.type('sable');
	const typed = await gameValue(page, 0, 'sable');
	expect('telephone: le jeu lit la saisie une seule fois', typed === 'sable', typed);
	await settled(page, 300);
	const filled = await page.screenshot({ clip: CODE_TEXT_AREA });
	if (shots) await page.screenshot({ path: `${shots}/clavier-apres.png` });
	const changed = await differingPixels(page, empty, filled);
	expect('telephone: la saisie est dessinee dans le champ', changed > 40, changed);
	const keys = await page.evaluate(() => (window as Probe).__keys);
	expect('telephone: aucune touche ne passe au jeu', keys === 0, keys);

	await page.evaluate((link) => navigator.clipboard.writeText(link), LINK);
	await page.keyboard.press('ControlOrMeta+A');
	await page.keyboard.press('ControlOrMeta+V');
	const pasted = await gameValue(page, 0, LINK);
	expect('telephone: lien colle en entier', pasted === LINK, pasted);
	await page.keyboard.press('Enter');
	await settled(page, 300);
	const holder = await page.evaluate(() => document.activeElement?.id ?? '');
	expect('telephone: Entree rend le focus au canevas', holder === 'canvas', holder);
	expect('telephone: valeur gardee apres Entree', (await gameValue(page, 0, LINK)) === LINK);

	await touch(page, session, NAME_FIELD.x, NAME_FIELD.y);
	await page.keyboard.press('ControlOrMeta+A');
	await page.keyboard.type('é'.repeat(20));
	const name = await gameValue(page, 1, 'é'.repeat(16));
	expect('telephone: nom limite a 32 octets', name === 'é'.repeat(16), name);

	await resize(page, { width: LANDSCAPE.width, height: 200 });
	await settled(page, 700);
	const size = await canvasSize(page);
	expect('clavier ouvert: canevas inchange', size[0] === 844 && size[1] === 390, size);
	const bottom = await page.evaluate(
		() => document.activeElement!.getBoundingClientRect().bottom
	);
	expect('clavier ouvert: champ visible', bottom <= 200, bottom);
	expect('clavier ouvert: scene a plat', !(await turned(page)));
	await resize(page, LANDSCAPE);
	await settled(page, 700);
	const rested = await page.evaluate(() => document.activeElement!.getBoundingClientRect().top);
	expect('clavier ferme: scene revenue en place', rested === 191, rested);
	await page.keyboard.press('Enter');
	await settled(page, 300);

	await touch(page, session, NAME_FIELD.x, NAME_FIELD.y);
	const reopened = await focusedLabel(page);
	expect('telephone: champ rouvert', reopened === 'Votre nom', reopened);
	await touch(page, session, BACKGROUND.x, BACKGROUND.y);
	const after = await page.evaluate(() => ({
		tag: document.activeElement?.tagName,
		id: document.activeElement?.id
	}));
	expect('telephone: toucher le fond ferme le clavier', after.id === 'canvas', after);
	expect('telephone: les champs restent apres le fond', (await inputCount(page)) === 2);

	await touch(page, session, PHONE_BACK.x, PHONE_BACK.y);
	expect('telephone: champs retires en quittant', (await inputCount(page)) === 0);
	await context.close();
}

async function uprightContext(viewport = PORTRAIT, screen = viewport, deviceScaleFactor = 1) {
	const context = await browser.newContext({
		locale: 'fr-FR',
		viewport,
		screen,
		deviceScaleFactor,
		hasTouch: true,
		isMobile: true,
		serviceWorkers: 'block'
	});
	await context.addInitScript(() => {
		delete (Element.prototype as { requestFullscreen?: unknown }).requestFullscreen;
	});
	await context.addInitScript(({ width, height }) => {
		Object.defineProperties(window.screen, {
			width: { get: () => width },
			height: { get: () => height }
		});
	}, screen);
	return context;
}

async function phoneUpright() {
	const context = await uprightContext();
	const page = await context.newPage();
	const session = await context.newCDPSession(page);
	await loaded(page);
	await page.evaluate(() => {
		const probe = window as Probe;
		const bridge = window.sandfightText!;
		const show = bridge.show;
		bridge.show = (fields) => {
			probe.__fields = fields;
			show(fields);
		};
	});
	const tap = async (at: { x: number; y: number }) => {
		const { x, y } = uprightPoint(at);
		await touch(page, session, x, y);
	};
	for (const [x, y] of PHONE_PATH_TO_JOIN) await tap({ x, y });
	expect('debout: pas de plein ecran', await page.evaluate(() => !document.fullscreenElement));
	expect('debout: deux champs sur Rejoindre', (await inputCount(page)) === 2);
	await capture(page, 'portrait-rejoindre');

	await tap(CODE_FIELD);
	const label = await focusedLabel(page);
	expect('debout: le toucher donne le focus au champ', label === 'Code ou lien', label);
	const clip = uprightArea(CODE_TEXT_AREA);
	const empty = await page.screenshot({ clip });
	await page.keyboard.type('sable');
	const typed = await gameValue(page, 0, 'sable');
	expect('debout: la saisie arrive au jeu', typed === 'sable', typed);
	await settled(page, 300);
	const changed = await differingPixels(page, empty, await page.screenshot({ clip }));
	expect('debout: la saisie est dessinee dans le champ', changed > 40, changed);

	const place = () =>
		page.evaluate(() => {
			const { x, y, bottom } = document.activeElement!.getBoundingClientRect();
			return { x, y, bottom };
		});
	const rest = await place();
	for (const height of [500, 300]) {
		await resize(page, { width: PORTRAIT.width, height });
		await settled(page, 700);
		const size = await canvasSize(page);
		expect(`debout clavier ${height}: canevas inchange`, size[0] === 844 && size[1] === 390, size);
		expect(`debout clavier ${height}: scene tournee`, await turned(page));
		const { bottom } = await place();
		expect(`debout clavier ${height}: champ visible`, bottom <= height, bottom);
		if (height === 300) await capture(page, 'portrait-clavier');
	}
	await resize(page, PORTRAIT);
	await settled(page, 700);
	const back = await place();
	expect('debout clavier ferme: scene revenue en place', back.x === rest.x && back.y === rest.y, [
		rest,
		back
	]);
	await page.keyboard.press('Enter');
	await settled(page, 300);

	await tap(PHONE_BACK);
	expect('debout: champs retires en quittant', (await inputCount(page)) === 0);
	await context.close();
}

async function hiddenBarUpright() {
	const context = await uprightContext();
	await context.addInitScript(() => {
		Object.defineProperty(window.visualViewport!, 'height', { get: () => 760 });
	});
	const page = await context.newPage();
	await loaded(page);
	await waitForCanvas(page, 760, 390);
	const size = await canvasSize(page);
	const box = await page.evaluate(() => {
		const canvas = document.querySelector('#canvas')!;
		const { left, top, right, bottom } = Element.prototype.getBoundingClientRect.call(canvas);
		return { left, top, right, bottom };
	});
	expect('barre cachee: canevas en 760x390', size[0] === 760 && size[1] === 390, size);
	expect('barre cachee: scene tournee', await turned(page));
	expect(
		'barre cachee: canevas dans 390x760',
		box.left >= 0 && box.top >= 0 && box.right <= 390 && box.bottom <= 760,
		box
	);
	await capture(page, 'portrait-barre-cachee');
	await context.close();
}

function barsPoint({ x, y }: { x: number; y: number }) {
	return { x: WITH_BARS.width - y * BARS_SCALE, y: x * BARS_SCALE };
}

async function watchWidths(page: Page) {
	await page.evaluate(() => {
		const probe = window as Probe;
		probe.__widths = 0;
		new MutationObserver((records) => {
			probe.__widths = (probe.__widths ?? 0) + records.length;
		}).observe(document.querySelector('#canvas')!, { attributeFilter: ['width'] });
	});
}

async function barsUpright() {
	const context = await uprightContext(WITH_BARS, PORTRAIT, 3);
	const page = await context.newPage();
	const session = await context.newCDPSession(page);
	await loaded(page);
	await waitForCanvas(page, BARS_GAME.width, BARS_GAME.height);
	const size = await canvasSize(page);
	expect(
		'barres: canevas 996x585',
		size[0] === BARS_GAME.width && size[1] === BARS_GAME.height,
		size
	);
	const shown = await page.evaluate(() => {
		const canvas = document.querySelector('#canvas')!;
		const { width, height } = Element.prototype.getBoundingClientRect.call(canvas);
		return { width, height };
	});
	const stretch = shown.height / shown.width / (size[0] / size[1]);
	expect('barres: proportions du jeu gardees', Math.abs(stretch - 1) <= 0.005, shown);
	const frame = await page.evaluate(() => {
		const element = document.querySelector('#canvas')!.parentElement!.parentElement!;
		const { x, y, width, height } = element.getBoundingClientRect();
		return { x, y, width, height };
	});
	const covers = (['x', 'y', 'width', 'height'] as const).every(
		(side) => Math.abs(frame[side] - { x: 0, y: 0, ...WITH_BARS }[side]) <= 0.5
	);
	expect('barres: la scene couvre la page sans bande', covers, frame);
	await capture(page, 'barres-menu');
	await watchWidths(page);
	await page.evaluate(() => {
		const probe = window as Probe;
		const bridge = window.sandfightText!;
		const show = bridge.show;
		bridge.show = (fields) => {
			probe.__fields = fields;
			show(fields);
		};
	});
	const tap = async (at: { x: number; y: number }) => {
		const { x, y } = barsPoint(at);
		await touch(page, session, x, y);
	};
	for (const [x, y] of BARS_PATH_TO_JOIN) await tap({ x, y });
	expect('barres: deux champs sur Rejoindre', (await inputCount(page)) === 2);
	await capture(page, 'barres-rejoindre');

	await tap(BARS_CODE_FIELD);
	const label = await focusedLabel(page);
	expect('barres: le toucher donne le focus au champ', label === 'Code ou lien', label);
	await page.keyboard.type('sable');
	const typed = await gameValue(page, 0, 'sable');
	expect('barres: la saisie arrive au jeu', typed === 'sable', typed);

	await resize(page, { width: WITH_BARS.width, height: 300 });
	await settled(page, 700);
	const typing = await canvasSize(page);
	expect(
		'barres clavier: canevas inchange',
		typing[0] === BARS_GAME.width && typing[1] === BARS_GAME.height,
		typing
	);
	const bottom = await page.evaluate(
		() => document.activeElement!.getBoundingClientRect().bottom
	);
	expect('barres clavier: champ visible', bottom <= 300, bottom);

	const held = await page.evaluate(() => (window as Probe).__widths);
	expect('barres clavier: aucun changement de largeur', held === 0, held);
	await resize(page, PORTRAIT);
	await waitForCanvas(page, 844, 390);
	await settled(page, 700);
	const full = await canvasSize(page);
	expect('barres parties: canevas 844x390', full[0] === 844 && full[1] === 390, full);
	const widths = await page.evaluate(() => (window as Probe).__widths ?? -1);
	expect('barres parties: au plus un changement de largeur', widths <= 1, widths);
	await page.keyboard.press('Enter');
	await settled(page, 300);

	await resize(page, WITH_BARS);
	await waitForCanvas(page, BARS_GAME.width, BARS_GAME.height);
	const before = await canvasSize(page);
	expect(
		'rotation avec barres: canevas 996x585 avant',
		before[0] === BARS_GAME.width && before[1] === BARS_GAME.height,
		before
	);
	await resize(page, TURNED_WITH_BARS);
	expect('rotation avec barres: scene a plat', await waitTurned(page, false));
	await waitForCanvas(page, TURNED_WITH_BARS.width, TURNED_WITH_BARS.height);
	const lying = await canvasSize(page);
	expect(
		'rotation avec barres: canevas 784x331',
		lying[0] === TURNED_WITH_BARS.width && lying[1] === TURNED_WITH_BARS.height,
		lying
	);
	await context.close();
}

async function padUpright() {
	const context = await uprightContext();
	await context.addInitScript(webKitTouchEvent);
	const page = await context.newPage();
	const errors: string[] = [];
	page.on('pageerror', (error) => errors.push(error.message));
	const session = await context.newCDPSession(page);
	await loaded(page);
	await startMatch(page, session, 'debout croix');
	const dpad = uprightArea(DPAD_AREA);
	const armArea = uprightArea(ARM_AREA);
	const yellows = async () => [
		await colored(page, dpad, 'yellow'),
		await colored(page, armArea, 'yellow')
	];

	await capture(page, 'portrait-partie');
	const rest = await yellows();
	const aimable = await live(page, 'arme');
	expect('debout: Triangle actif', aimable);
	await hold(page, session, [uprightPoint(DPAD_UP), uprightPoint(ARM)]);
	const both = await yellows();
	expect('debout deux doigts: tenus', both[0] > 200 && both[1] > 200, both);
	await lift(page, session, 'touchCancel');
	const after = await yellows();
	expect(
		'debout deux doigts: croix relachee, visee fine gardee',
		after[0] - rest[0] < LIT && after[1] - rest[1] > LIT,
		[rest, after]
	);
	await hold(page, session, [uprightPoint(ARM)]);
	await lift(page, session, 'touchEnd');
	const off = await yellows();
	expect('debout appui long: visee fine eteinte', off[1] - rest[1] < LIT, [rest, off]);

	const flush = await offered(page, 'croix');
	await notch(page, UPRIGHT_NOTCH);
	const area = uprightArea(NOTCHED_DPAD_AREA);
	await movedIn(page, 'debout encoche', flush);
	const idle = await colored(page, area, 'yellow');
	await hold(page, session, [uprightPoint(NOTCHED_DPAD_UP)]);
	const pressed = await colored(page, area, 'yellow');
	expect('debout encoche: la zone tactile suit', pressed - idle > 200, [idle, pressed]);
	await lift(page, session, 'touchEnd');
	expect('debout: aucune erreur de page', errors.length === 0, errors);
	await context.close();
}

async function arrival() {
	for (const touches of [true, false]) {
		const context = await browser.newContext({
			locale: 'fr-FR',
			viewport: touches ? LANDSCAPE : { width: 1280, height: 720 },
			hasTouch: touches,
			isMobile: touches,
			serviceWorkers: 'block'
		});
		const page = await context.newPage();
		await page.goto(origin);
		await page.waitForLoadState('networkidle');
		const link = page.locator('a[href$="play"]:visible').first();
		if (touches) await link.tap();
		else await link.click();
		await page.waitForSelector('#canvas', { state: 'attached' });
		const fullscreen = await page
			.waitForFunction(() => document.fullscreenElement !== null, null, { timeout: 3000 })
			.then(() => true)
			.catch(() => false);
		if (touches) expect('arrivee tactile: plein ecran sans autre toucher', fullscreen);
		else expect('arrivee souris: pas de plein ecran', !fullscreen);
		await context.close();
	}
}

function screenViewport() {
	const draw = WebGL2RenderingContext.prototype.viewport;
	WebGL2RenderingContext.prototype.viewport = function (x, y, width, height) {
		if (!this.getParameter(this.FRAMEBUFFER_BINDING)) (window as Probe).__viewport = [width, height];
		draw.call(this, x, y, width, height);
	};
}

async function drawnSize(page: Page, width: number, height: number, label: string) {
	await page
		.waitForFunction(
			([w, h]) => (window as Probe).__viewport?.join() === `${w},${h}`,
			[width, height],
			{ timeout: 10000 }
		)
		.catch(() => {});
	const drawn = await page.evaluate(() => (window as Probe).__viewport);
	expect(
		`${label}: zone de dessin ${width}x${height}`,
		drawn?.[0] === width && drawn[1] === height,
		drawn
	);
}

function spyVibrations(supported: boolean) {
	const probe = window as Probe;
	probe.__buzzes = [];
	Object.defineProperty(Navigator.prototype, 'vibrate', {
		configurable: true,
		value: supported
			? (duration: number) => {
					probe.__buzzes!.push(duration);
					return true;
				}
			: undefined
	});
}

function muteVibrations() {
	localStorage.setItem('sandfight.settings', JSON.stringify({ version: 1, vibration: false }));
}

async function vibrations() {
	for (const [label, supported, muted] of [
		['vibrations actives', true, false],
		['vibrations coupees', true, true],
		['sans vibreur', false, false]
	] as const) {
		const context = await browser.newContext({
			locale: 'fr-FR',
			viewport: LANDSCAPE,
			hasTouch: true,
			isMobile: true,
			serviceWorkers: 'block'
		});
		await context.addInitScript(spyVibrations, supported);
		if (muted) await context.addInitScript(muteVibrations);
		const page = await context.newPage();
		const errors: string[] = [];
		page.on('pageerror', (error) => errors.push(error.message));
		const session = await context.newCDPSession(page);
		await loaded(page);
		await startMatch(page, session, label);
		await page.evaluate(() => ((window as Probe).__buzzes = []));
		const jump = (await offered(page, 'saut'))!;
		await hold(page, session, [{ x: jump.x + jump.width / 2, y: jump.y + jump.height / 2 }]);
		await lift(page, session, 'touchEnd');
		const buzzes = await page.evaluate(() => (window as Probe).__buzzes ?? []);
		if (supported && !muted) {
			expect(`${label}: l'appui fait vibrer`, buzzes.includes(10), buzzes);
		} else {
			expect(`${label}: aucune vibration`, buzzes.length === 0, buzzes);
		}
		expect(`${label}: aucune erreur de page`, errors.length === 0, errors);
		await context.close();
	}
}

async function arrivalMatch() {
	for (const [viewport, label] of [
		[LANDSCAPE, 'lien couche'],
		[PORTRAIT, 'lien debout']
	] as const) {
		const context = await browser.newContext({
			locale: 'fr-FR',
			viewport,
			hasTouch: true,
			isMobile: true,
			serviceWorkers: 'block'
		});
		await context.addInitScript(screenViewport);
		const page = await context.newPage();
		const session = await context.newCDPSession(page);
		await page.goto(origin);
		await page.waitForLoadState('networkidle');
		await page.locator('a[href$="play"]:visible').first().tap();
		await page.waitForSelector('#canvas', { state: 'attached' });
		await page.waitForFunction(() => document.querySelector('progress') === null, null, {
			timeout: 90000
		});
		await settled(page, 1500);
		const fullscreen = await page.evaluate(() => document.fullscreenElement !== null);
		expect(`${label}: plein ecran`, fullscreen);
		await drawnSize(page, 844, 390, label);
		await startMatch(page, session, label);
		if (viewport === LANDSCAPE) {
			await resize(page, { width: 700, height: 390 });
			await waitForCanvas(page, 700, 390);
			const size = await canvasSize(page);
			expect(`${label} sorti: canevas 700x390`, size[0] === 700 && size[1] === 390, size);
			await drawnSize(page, 700, 390, `${label} sorti`);
		}
		await context.close();
	}
}

function webKitTouchEvent() {
	const Native = window.TouchEvent;
	window.TouchEvent = class extends Native {
		constructor(type: string, init?: TouchEventInit) {
			const lists = [init?.touches, init?.targetTouches, init?.changedTouches];
			if (lists.some((list) => Array.isArray(list))) throw new TypeError('Type error');
			super(type, init);
		}
	};
}

async function colored(page: Page, area: Area, wanted: 'white' | 'yellow'): Promise<number> {
	const shot = (await page.screenshot({ clip: area })).toString('base64');
	return page.evaluate(
		async ([data, color]) => {
			const image = new Image();
			image.src = `data:image/png;base64,${data}`;
			await image.decode();
			const copy = document.createElement('canvas');
			copy.width = image.width;
			copy.height = image.height;
			const context = copy.getContext('2d')!;
			context.drawImage(image, 0, 0);
			const pixels = context.getImageData(0, 0, copy.width, copy.height).data;
			let found = 0;
			for (let i = 0; i < pixels.length; i += 4) {
				const [red, green, blue] = [pixels[i], pixels[i + 1], pixels[i + 2]];
				if (color === 'white' && red > 235 && green > 235 && blue > 235) found += 1;
				if (color === 'yellow' && red > 140 && green > 130 && red - blue > 50) found += 1;
			}
			return found;
		},
		[shot, wanted]
	);
}

async function offered(page: Page, name: string) {
	return page.evaluate(
		(wanted) => (window.sandfightPads ??= []).find((pad) => pad.name === wanted),
		name
	);
}

async function live(page: Page, name: string): Promise<boolean> {
	const pad = await offered(page, name);
	return pad !== undefined && !pad.idle;
}

async function matchStarted(page: Page): Promise<boolean> {
	const until = Date.now() + 60000;
	while (Date.now() < until) {
		await settled(page, 1000);
		if ((await live(page, 'croix')) && (await live(page, 'arme'))) return true;
	}
	return false;
}

async function startMatch(page: Page, session: CDPSession, label: string) {
	const upright = await turned(page);
	for (const [x, y] of PHONE_PATH_TO_MATCH) {
		const at = upright ? uprightPoint({ x, y }) : { x, y };
		await touch(page, session, at.x, at.y);
	}
	const started = await matchStarted(page);
	expect(`${label}: partie demarree`, started);
	if (!started) {
		await capture(page, `${label}-sans-partie`);
		throw new Error(`${label}: partie non demarree`);
	}
}

async function hold(page: Page, session: CDPSession, points: { x: number; y: number }[]) {
	await session.send('Input.dispatchTouchEvent', {
		type: 'touchStart',
		touchPoints: points.map((point, id) => ({ ...point, id }))
	});
	await settled(page, 900);
}

async function lift(page: Page, session: CDPSession, type: 'touchEnd' | 'touchCancel') {
	await session.send('Input.dispatchTouchEvent', { type, touchPoints: [] });
	await settled(page, 900);
}

async function notch(page: Page, sides: Record<string, number>) {
	await page.evaluate((insets) => {
		for (const [side, value] of Object.entries(insets)) {
			document.documentElement.style.setProperty(`--sf-safe-${side}`, `${value}px`);
		}
	}, sides);
	await settled(page, 900);
}

async function movedIn(page: Page, label: string, flush: Pad | undefined) {
	const moved = await offered(page, 'croix');
	const followed =
		flush !== undefined &&
		moved !== undefined &&
		flush.x < NOTCH.left &&
		moved.x >= NOTCH.left &&
		moved.y + moved.height <= LANDSCAPE.height - NOTCH.bottom;
	expect(`${label}: manette rentree`, followed, [flush, moved]);
}

async function phoneLifts() {
	const context = await browser.newContext({
		locale: 'fr-FR',
		viewport: LANDSCAPE,
		hasTouch: true,
		isMobile: true,
		serviceWorkers: 'block'
	});
	await context.addInitScript(webKitTouchEvent);
	const page = await context.newPage();
	const errors: string[] = [];
	page.on('pageerror', (error) => errors.push(error.message));
	const session = await context.newCDPSession(page);
	await loaded(page);
	await page.evaluate(() => {
		const probe = window as Probe;
		probe.__lifted = [];
		for (const type of ['touchend', 'touchcancel'] as const) {
			window.addEventListener(
				type,
				(event) => {
					if (event.isTrusted) probe.__lifted!.push(`${type} ${event.changedTouches.length}`);
				},
				true
			);
		}
	});
	await startMatch(page, session, 'croix');
	const rest = [
		await colored(page, DPAD_AREA, 'yellow'),
		await colored(page, ARM_AREA, 'yellow')
	];
	await hold(page, session, [DPAD_UP]);
	const held = await colored(page, DPAD_AREA, 'yellow');
	expect('croix: tenue', held > 200, held);
	await lift(page, session, 'touchCancel');
	const cancelled = await colored(page, DPAD_AREA, 'yellow');
	expect('croix: relachee apres touchcancel', cancelled - rest[0] < LIT, [rest[0], cancelled]);

	const aimable = await live(page, 'arme');
	expect('deux doigts: Triangle actif', aimable);
	await hold(page, session, [DPAD_UP, ARM]);
	const both = [
		await colored(page, DPAD_AREA, 'yellow'),
		await colored(page, ARM_AREA, 'yellow')
	];
	expect('deux doigts: tenus', both[0] > 200 && both[1] > 200, both);
	await page.evaluate(() => ((window as Probe).__lifted = []));
	await lift(page, session, 'touchCancel');
	const lifted = await page.evaluate(() => (window as Probe).__lifted);
	expect('deux doigts: leves ensemble', lifted?.join() === 'touchcancel 2', lifted);
	const after = [
		await colored(page, DPAD_AREA, 'yellow'),
		await colored(page, ARM_AREA, 'yellow')
	];
	expect(
		'deux doigts: croix relachee, visee fine gardee',
		after[0] - rest[0] < LIT && after[1] - rest[1] > LIT,
		[rest, after]
	);
	await hold(page, session, [ARM]);
	await lift(page, session, 'touchEnd');
	const off = await colored(page, ARM_AREA, 'yellow');
	expect('appui long: visee fine eteinte', off - rest[1] < LIT, [rest[1], off]);
	const flush = await offered(page, 'croix');
	await notch(page, NOTCH);
	await movedIn(page, 'encoche', flush);
	const idle = await colored(page, NOTCHED_DPAD_AREA, 'yellow');
	await hold(page, session, [NOTCHED_DPAD_UP]);
	const pressed = await colored(page, NOTCHED_DPAD_AREA, 'yellow');
	expect('encoche: la zone tactile suit', pressed - idle > 200, [idle, pressed]);
	await lift(page, session, 'touchEnd');
	expect('levees: aucune erreur de page', errors.length === 0, errors);
	await context.close();
}

async function diagnosticMode() {
	const context = await browser.newContext({
		locale: 'fr-FR',
		viewport: LANDSCAPE,
		hasTouch: true,
		isMobile: true,
		serviceWorkers: 'block'
	});
	const page = await context.newPage();
	const session = await context.newCDPSession(page);
	await loaded(page);
	await touch(page, session, BACKGROUND.x, BACKGROUND.y);
	const absent = await page.locator('[data-diagnostic], [data-mark]').count();
	expect('diagnostic: aucun element sans ?diag', absent === 0, absent);

	await loaded(page, '/play?diag');
	expect('diagnostic: calque present', (await page.locator('[data-diagnostic]').count()) === 1);
	await startMatch(page, session, 'diagnostic');
	await hold(page, session, [JUMP]);
	const pressed = await colored(page, JUMP_AREA, 'yellow');
	await lift(page, session, 'touchEnd');
	const released = await colored(page, JUMP_AREA, 'yellow');
	expect('diagnostic: le jeu recoit l appui sur Saut', pressed - released > 100, [
		pressed,
		released
	]);
	const mark = page.locator('[data-mark]').last();
	const kind = await mark.getAttribute('data-mark');
	const box = (await mark.boundingBox())!;
	const centre = [box.x + box.width / 2, box.y + box.height / 2];
	const dot = await colored(page, { x: JUMP.x - 5, y: JUMP.y - 5, width: 10, height: 10 }, 'yellow');
	expect(
		'diagnostic: un point jaune reste sur Saut',
		kind === 'canvas' && centre[0] === JUMP.x && centre[1] === JUMP.y && dot >= 80,
		{ kind, centre, dot }
	);
	await context.close();
}

async function desktopRelease() {
	const context = await browser.newContext({
		locale: 'fr-FR',
		viewport: LESSON_VIEWPORT,
		serviceWorkers: 'block'
	});
	const page = await context.newPage();
	await loaded(page);
	await followPath(page, DESKTOP_PATH_TO_LESSON);
	const terrain = () => page.screenshot({ clip: TERRAIN_AREA });
	const settle = () => settled(page, 900);

	await page.mouse.move(DRAG_FROM.x, DRAG_FROM.y);
	await page.mouse.wheel(0, -100);
	await settle();
	await page.mouse.wheel(0, -100);
	await settle();
	const still = await terrain();
	await page.mouse.down({ button: 'right' });
	await settle();
	await page.mouse.move(DRAG_TO.x, DRAG_TO.y, { steps: 5 });
	await settle();
	const dragged = await differingPixels(page, still, await terrain());
	expect('bureau: le clic droit tenu fait glisser la camera', dragged > 2000, dragged);

	await page.evaluate(() => {
		const cover = document.createElement('div');
		cover.id = 'e2e-cover';
		cover.style.cssText = 'position:fixed;right:0;bottom:0;width:100px;height:120px;z-index:50';
		document.body.appendChild(cover);
	});
	await page.mouse.move(OUTSIDE.x, OUTSIDE.y);
	await settle();
	await page.mouse.up({ button: 'right' });
	await page.evaluate(() => document.querySelector('#e2e-cover')!.remove());
	await settle();
	const released = await terrain();
	await page.mouse.move(MOVE_AFTER.x, MOVE_AFTER.y, { steps: 5 });
	await settle();
	const glided = await differingPixels(page, released, await terrain());
	expect('bureau: relache hors du canevas, la camera ne glisse plus', glided < 200, glided);
	await context.close();
}

async function desktopFields() {
	const context = await browser.newContext({
		locale: 'fr-FR',
		viewport: { width: 1280, height: 720 },
		serviceWorkers: 'block'
	});
	const page = await context.newPage();
	await loaded(page);
	for (const [x, y] of DESKTOP_PATH_TO_JOIN) await click(page, x, y);
	await click(page, DESKTOP_CODE_FIELD.x, DESKTOP_CODE_FIELD.y);
	const empty = await page.screenshot({ clip: DESKTOP_TEXT_AREA });
	await page.keyboard.type('sable', { delay: 80 });
	await settled(page, 500);
	const filled = await page.screenshot({ clip: DESKTOP_TEXT_AREA });
	const changed = await differingPixels(page, empty, filled);
	expect('bureau: raygui garde la saisie', changed > 40, changed);
	expect('bureau: aucun champ natif', (await inputCount(page)) === 0);
	await context.close();
}

async function servedViewport() {
	for (const path of ['/', '/play']) {
		const html = await (await fetch(`${origin}${path}`)).text();
		const served = /<meta name="viewport" content="([^"]*)"/.exec(html)?.[1] ?? '';
		expect(
			`meta viewport: cover des le HTML servi (${path})`,
			served.includes('viewport-fit=cover'),
			served
		);
	}
}

async function shrunkContainer() {
	const context = await browser.newContext({
		locale: 'fr-FR',
		viewport: { width: 1280, height: 720 },
		serviceWorkers: 'block'
	});
	const page = await context.newPage();
	await loaded(page);
	await waitForCanvas(page, 1280, 720);
	await page.evaluate(() => {
		(window as Probe).__resizes = 0;
		window.addEventListener('resize', () => {
			(window as Probe).__resizes = ((window as Probe).__resizes ?? 0) + 1;
		});
		const box = document.querySelector<HTMLElement>('#canvas')!.closest<HTMLElement>('.fixed')!;
		box.style.right = '200px';
		box.style.bottom = '100px';
	});
	await waitForCanvas(page, 1080, 620);
	const size = await canvasSize(page);
	const resizes = await page.evaluate(() => (window as Probe).__resizes);
	expect(
		'le conteneur retrecit sans evenement resize, le canevas suit',
		size[0] === 1080 && size[1] === 620 && resizes === 0,
		{ size, resizes }
	);
	await context.close();
}

async function spread(page: Page, session: CDPSession, x: number, y: number) {
	const fingers = (gap: number) => [
		{ x: x - gap, y, id: 0 },
		{ x: x + gap, y, id: 1 }
	];
	await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: fingers(40) });
	for (let gap = 50; gap <= 200; gap += 10) {
		await session.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: fingers(gap) });
		await page.waitForTimeout(16);
	}
	await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
}

async function pinch() {
	const context = await browser.newContext({
		locale: 'fr-FR',
		viewport: LANDSCAPE,
		hasTouch: true,
		isMobile: true,
		serviceWorkers: 'block'
	});
	const page = await context.newPage();
	const session = await context.newCDPSession(page);
	await page.route('**/game/sandfight.wasm', () => {});
	await page.goto(`${origin}/play`);
	await page.waitForSelector('script[data-sandfight]', { state: 'attached' });
	await page.evaluate(() => {
		document.querySelector<HTMLMetaElement>('meta[name="viewport"]')!.content =
			'width=device-width, initial-scale=1, viewport-fit=cover';
		for (const element of document.querySelectorAll<HTMLElement>('*')) {
			element.style.touchAction = 'auto';
		}
	});
	await page.evaluate(() => {
		(window as Probe).__moves = [];
		window.addEventListener('touchmove', (event) =>
			(window as Probe).__moves!.push(event.defaultPrevented)
		);
	});
	await page.waitForTimeout(500);
	await spread(page, session, LANDSCAPE.width / 2, LANDSCAPE.height / 2);
	await page.waitForTimeout(700);
	const scale = await page.evaluate(() => window.visualViewport!.scale);
	const moves = await page.evaluate(() => (window as Probe).__moves!);
	expect('un pincement ne zoome pas la page', scale === 1, scale);
	expect('un pincement est annule par la page', moves.length > 0 && moves.every(Boolean), moves);
	await context.close();
}

async function leftFullscreen() {
	const context = await browser.newContext({
		locale: 'fr-FR',
		viewport: LANDSCAPE,
		hasTouch: true,
		isMobile: true,
		serviceWorkers: 'block'
	});
	const page = await context.newPage();
	const session = await context.newCDPSession(page);
	await loaded(page);
	const fullscreen = () => page.evaluate(() => document.fullscreenElement !== null);
	await touch(page, session, BACKGROUND.x, BACKGROUND.y);
	expect('sortie du plein ecran: plein ecran au premier toucher', await fullscreen());
	await page.evaluate(() => document.exitFullscreen());
	await page.waitForTimeout(2100);
	await touch(page, session, BACKGROUND.x, BACKGROUND.y);
	expect('sortie du plein ecran : le toucher suivant redemande', await fullscreen());
	await context.close();
}

const WHEEL_AT = { x: 910, y: 260 };

async function wheeled(page: Page, delta: number, times: number): Promise<Buffer> {
	for (let i = 0; i < times; i += 1) await page.mouse.wheel(0, delta);
	await settled(page, 1200);
	return page.screenshot({ clip: TERRAIN_AREA });
}

const DRIFT = 8;

async function alignedDifference(page: Page, before: Buffer, after: Buffer): Promise<number> {
	return page.evaluate(
		async ({ encoded, drift }) => {
			const [first, second] = await Promise.all(
				encoded.map(async (data) => {
					const image = new Image();
					image.src = `data:image/png;base64,${data}`;
					await image.decode();
					const copy = document.createElement('canvas');
					copy.width = image.width;
					copy.height = image.height;
					const context = copy.getContext('2d')!;
					context.drawImage(image, 0, 0);
					return context.getImageData(0, 0, copy.width, copy.height);
				})
			);
			let best = Infinity;
			for (let dy = -drift; dy <= drift; dy += 1) {
				for (let dx = -drift; dx <= drift; dx += 1) {
					let changed = 0;
					for (let y = drift; y < first.height - drift; y += 1) {
						for (let x = drift; x < first.width - drift; x += 1) {
							const i = (y * first.width + x) * 4;
							const j = ((y + dy) * first.width + x + dx) * 4;
							if (
								Math.abs(first.data[i] - second.data[j]) > 24 ||
								Math.abs(first.data[i + 1] - second.data[j + 1]) > 24
							)
								changed += 1;
						}
					}
					best = Math.min(best, changed);
				}
			}
			return best;
		},
		{ encoded: [before.toString('base64'), after.toString('base64')], drift: DRIFT }
	);
}

async function desktopWheel() {
	const context = await browser.newContext({
		locale: 'fr-FR',
		viewport: LESSON_VIEWPORT,
		serviceWorkers: 'block'
	});
	const page = await context.newPage();
	await loaded(page);
	await followPath(page, DESKTOP_PATH_TO_LESSON);
	await page.mouse.move(WHEEL_AT.x, WHEEL_AT.y);
	const widest = async () => {
		for (let i = 0; i < 8; i += 1) {
			await page.mouse.wheel(0, 100);
			await settled(page, 80);
		}
		return wheeled(page, 100, 1);
	};
	const rest = await widest();
	const nudged = await differingPixels(page, rest, await wheeled(page, -4, 10));
	expect('molette: dix pas de 4 px ne zooment pas', nudged < 200, nudged);

	const fromRest = async (delta: number, times: number) => {
		await widest();
		return wheeled(page, delta, times);
	};
	const notch = await fromRest(-100, 1);
	const moved = await differingPixels(page, rest, notch);
	expect('molette: un cran de 100 px zoome', moved > 2000, moved);

	const added = await alignedDifference(page, notch, await fromRest(-4, 25));
	expect('molette: 100 px en petits pas valent un cran', added < 4000, added);

	const large = await alignedDifference(page, notch, await fromRest(-120, 1));
	expect('molette: un cran de 120 px change un seul niveau', large < 4000, large);

	const further = await alignedDifference(page, notch, await wheeled(page, -100, 1));
	expect('molette: un second cran zoome encore', further > 8000, further);
	await context.close();
}

function darkPixels(png: Buffer, area: Area): number {
	const { width, data } = decode(png);
	let found = 0;
	for (let y = area.y; y < area.y + area.height; y++) {
		for (let x = area.x; x < area.x + area.width; x++) {
			const at = (y * width + x) * 4;
			if (Math.max(data[at], data[at + 1], data[at + 2]) < DARK) found += 1;
		}
	}
	return found;
}

async function chargeWhileHeld(page: GamePage, touch: boolean, name: string): Promise<number> {
	if (touch) await page.press(PAD_FIRE.x, PAD_FIRE.y);
	else await page.down('Space');
	await page.step(20);
	const { png } = await page.picture(name);
	if (shots) await Bun.write(`${shots}/${name}.png`, png);
	if (touch) await page.lift();
	else await page.up('Space');
	await page.step(6);
	return darkPixels(png, touch ? PAD_GAUGE_AREA : GAUGE_AREA);
}

async function swapsToTheRocket(touch: boolean) {
	const label = touch ? 'arme au doigt' : 'arme au clavier';
	const page = await GamePage.open(browser, origin, {
		query: '',
		touch,
		settings: TURRET_PASSED,
		viewport: { width: 1280, height: 720 }
	});
	await page.step(60);
	for (const { x, y } of [...PATH_TO_TUTORIAL, BUILDINGS_TAB, TURRET_HARD]) {
		if (touch) await page.touch(x, y);
		else await page.click(x, y);
		await page.step(30);
	}
	await page.step(60);
	const sentry = await chargeWhileHeld(page, touch, `${label} sentinelle`);
	expect(`${label}: pas de jauge avec la sentinelle`, sentry < GAUGE_ABSENT, sentry);
	if (touch) await page.touch(PAD_WEAPON.x, PAD_WEAPON.y);
	else await page.key('Tab');
	const rocket = await chargeWhileHeld(page, touch, `${label} roquette`);
	expect(`${label}: la jauge de la roquette apparait`, rocket > GAUGE_SHOWN, rocket);
	await page.close();
}

async function weaponSwap() {
	await swapsToTheRocket(false);
	await swapsToTheRocket(true);
}

const BULB_BUBBLE = { x: 150, y: 80, width: 540, height: 60 };
const PHONE_SCREEN: Screen = {
	size: { width: 844, height: 390 },
	inset: { left: 0, top: 0, right: 0, bottom: 0 }
};
const NOTCHED_SCREEN: Screen = {
	size: { width: 784, height: 331 },
	inset: { left: 59, top: 0, right: 0, bottom: 21 }
};
const PRESSES_AT_ONCE = 3;
const AIM_FRAMES = 30;

async function briefTap() {
	const page = await openButtons(browser, origin, 'mission', PHONE_SCREEN);
	const bulb = (await targets(page)).find(({ name }) => name === 'indice')!.point;
	const closed = (await page.picture('indice-ferme')).png;
	await page.instantTap(bulb.x, bulb.y);
	await page.step(30);
	const opened = (await page.picture('indice-ouvert')).png;
	await page.instantTap(bulb.x, bulb.y);
	await page.step(30);
	const again = (await page.picture('indice-referme')).png;
	await page.touch(bulb.x, bulb.y);
	const held = (await page.picture('indice-tenu')).png;
	await page.close();
	const open = changedPixels(closed, opened, BULB_BUBBLE);
	const left = changedPixels(closed, again, BULB_BUBBLE);
	const once = changedPixels(closed, held, BULB_BUBBLE);
	expect('tap bref: l indice s ouvre', open > 10000, open);
	expect('tap bref: l indice se referme', left * 4 < open, { open, left });
	expect('tap tenu: un seul appui compte', once * 2 > open, { open, once });
}

async function pressedButtons(mode: Mode, screen: Screen) {
	const label = `boutons ${mode} ${screen.size.width}x${screen.size.height}`;
	const still = await openButtons(browser, origin, mode, screen);
	const all = await targets(still);
	const control = await film(still);
	await still.close();
	const offered = all.filter((target) => !target.idle);
	expect(`${label}: des boutons sont proposés`, offered.length >= 8, offered.length);
	const queue = [...offered];
	const work = async () => {
		for (let target = queue.shift(); target; target = queue.shift()) {
			const page = await openButtons(browser, origin, mode, screen);
			const measured = measure(control, await film(page, target.point), target, all);
			await page.close();
			expect(`${label}: ${target.name}`, !measured.muet, {
				bouton: measured.pixelsDansLeBouton,
				effet: measured.effetMesure
			});
		}
	};
	await Promise.all(Array.from({ length: PRESSES_AT_ONCE }, work));
}

async function aimedAfter(precise: boolean): Promise<Buffer> {
	const page = await openButtons(browser, origin, 'mission', NOTCHED_SCREEN);
	const all = await targets(page);
	const at = (wanted: string) => all.find(({ name }) => name === wanted)!.point;
	if (precise) await page.fingers('touchStart', [at('arme')]);
	await page.step(33);
	if (precise) await page.lift();
	await page.fingers('touchStart', [at('croix-haut')]);
	await page.step(AIM_FRAMES);
	await page.lift();
	await page.step(AIM_FRAMES);
	const { png } = await page.picture('visee');
	await page.close();
	return png;
}

async function touchButtons() {
	for (const screen of [NOTCHED_SCREEN, PHONE_SCREEN]) {
		await pressedButtons('mission', screen);
		await pressedButtons('bataille', screen);
	}
	const slowed = changedPixels(await aimedAfter(false), await aimedAfter(true), {
		x: 150,
		y: 80,
		width: 400,
		height: 180
	});
	expect('boutons: la visée fine ralentit la visée', slowed > 100, slowed);
}

async function tutorial() {
	const context = await browser.newContext({
		locale: 'fr-FR',
		viewport: { width: 1280, height: 720 },
		serviceWorkers: 'block'
	});
	const page = await context.newPage();
	const errors: string[] = [];
	page.on('pageerror', (error) => errors.push(error.message));
	await loaded(page);
	await followPath(page, PATH_TO_TUTORIAL);
	const listed = await page.screenshot({ clip: MISSION_PANEL_AREA });
	await capture(page, 'tutoriel-page');
	await followPath(page, [ROCKET_MISSION]);
	await settled(page, 1500);
	const playing = await page.screenshot({ clip: MISSION_PANEL_AREA });
	await capture(page, 'tutoriel-mission');
	const panel = await differingPixels(page, listed, playing);
	expect('tutoriel: le panneau de mission est affiche', panel > 4000, panel);
	const before = await page.screenshot();
	await page.keyboard.down('Escape');
	await settled(page, 150);
	await page.keyboard.up('Escape');
	await settled(page, 900);
	await capture(page, 'tutoriel-pause');
	const paused = await differingPixels(page, before, await page.screenshot());
	expect('tutoriel: Echap ouvre la pause', paused > 20000, paused);
	expect('tutoriel: aucune erreur de page', errors.length === 0, errors);
	await context.close();
}

async function drawnSizes(page: Page) {
	return page.evaluate(() => {
		const canvas = document.querySelector<HTMLCanvasElement>('#canvas')!;
		const gl = canvas.getContext('webgl2') ?? canvas.getContext('webgl')!;
		const [, , width, height] = gl.getParameter(gl.VIEWPORT) as Int32Array;
		return {
			css: [canvas.clientWidth, canvas.clientHeight],
			canvas: [canvas.width, canvas.height],
			viewport: [width, height]
		};
	});
}

async function slowStart() {
	const context = await browser.newContext({
		locale: 'fr-FR',
		viewport: LANDSCAPE,
		hasTouch: true,
		isMobile: true,
		serviceWorkers: 'block'
	});
	const page = await context.newPage();
	const session = await context.newCDPSession(page);
	let release = () => {};
	const held = new Promise<void>((done) => {
		release = done;
	});
	await page.route('**/game/sandfight.wasm', async (route) => {
		await held;
		await route.continue();
	});
	await page.goto(origin);
	await page.waitForLoadState('networkidle');
	await session.send('Emulation.setCPUThrottlingRate', { rate: SLOW_RATE });
	await page.locator('a[href$="play"]:visible').first().tap();
	await page.waitForFunction(() => document.fullscreenElement !== null, null, { timeout: 30000 });
	release();
	await page.waitForFunction(() => document.querySelector('progress') === null, null, {
		timeout: 90000
	});
	await settled(page, 3000);
	const sizes = await drawnSizes(page);
	expect(
		'demarrage lent: viewport et canevas a la taille CSS',
		[sizes.canvas, sizes.viewport].every((size) => size.join() === sizes.css.join()),
		sizes
	);
	await session.send('Emulation.setCPUThrottlingRate', { rate: 1 });
	await settled(page, 1500);
	const lit = await colored(page, PHONE_PLAY_AREA, 'yellow');
	await capture(page, 'demarrage-lent');
	await touch(page, session, PHONE_PLAY.x, PHONE_PLAY.y);
	const left = await colored(page, PHONE_PLAY_AREA, 'yellow');
	expect('demarrage lent: un appui sur Jouer agit', lit > 4000 && left < lit / 2, [lit, left]);
	await context.close();
}

async function watchMeta(page: Page) {
	await page.evaluate(() => {
		const probe = window as Probe;
		probe.__metas = [];
		const meta = document.querySelector<HTMLMetaElement>('meta[name="viewport"]')!;
		new MutationObserver(() => {
			probe.__metas!.push({
				at: performance.now(),
				cover: meta.content.includes('viewport-fit=cover')
			});
		}).observe(meta, { attributeFilter: ['content'] });
	});
}

async function lostCover() {
	const context = await uprightContext(ISLAND_UPRIGHT, ISLAND_SCREEN, 3);
	const page = await context.newPage();
	await loaded(page);
	await watchMeta(page);
	await page.evaluate(() => {
		const probe = window as Probe;
		probe.__marker = true;
		window.addEventListener('resize', () => (probe.__turnedAt ??= performance.now()), true);
	});
	const metas = () => page.evaluate(() => (window as Probe).__metas!);
	await resize(page, ISLAND_LOST);
	await page.waitForFunction(() => (window as Probe).__metas!.length > 0, null, {
		timeout: 30000,
		polling: 20
	});
	await resize(page, ISLAND_COVERED);
	await notch(page, ISLAND);
	await waitForCanvas(page, ISLAND_COVERED.width, ISLAND_COVERED.height);
	const size = await canvasSize(page);
	expect(
		'ilot: canevas 784x331',
		size[0] === ISLAND_COVERED.width && size[1] === ISLAND_COVERED.height,
		size
	);
	await settled(page, 1500);
	const turnedAt = await page.evaluate(() => (window as Probe).__turnedAt ?? 0);
	const [first, ...others] = await metas();
	expect('ilot: cover retire', first.cover === false, first);
	expect('ilot: retrait apres stabilisation', first.at - turnedAt >= SETTLE_MS, first.at - turnedAt);
	expect('ilot: cover remis', others.at(-1)?.cover === true, others);
	const state = await page.evaluate(() => ({
		navigations: performance.getEntriesByType('navigation').length,
		marker: (window as Probe).__marker === true,
		content: document.querySelector<HTMLMetaElement>('meta[name="viewport"]')!.content
	}));
	expect(
		'ilot: aucun rechargement et meta couvrante',
		state.navigations === 1 && state.marker && state.content.includes('viewport-fit=cover'),
		state
	);
	await context.close();
}

function bandInsets({
	width,
	delay,
	insets
}: {
	width: number;
	delay: number;
	insets: Record<string, number>;
}) {
	const apply = () => {
		for (const [side, value] of Object.entries(insets)) {
			const name = `--sf-safe-${side}`;
			if (window.innerWidth === width) {
				document.documentElement.style.setProperty(name, `${value}px`);
			} else {
				document.documentElement.style.removeProperty(name);
			}
		}
	};
	const applyLate = () => setTimeout(apply, delay);
	document.addEventListener('DOMContentLoaded', apply);
	window.addEventListener('resize', applyLate);
}

async function bandContext() {
	const context = await uprightContext();
	await context.addInitScript(bandInsets, {
		width: BAND_LOST.width,
		delay: LATE_INSETS_MS,
		insets: BAND_INSETS
	});
	const page = await context.newPage();
	const session = await context.newCDPSession(page);
	const loads = { count: 0 };
	page.on('load', () => (loads.count += 1));
	return { context, page, session, loads };
}

async function started(page: Page) {
	await page.waitForFunction(() => document.querySelector('progress') === null, null, {
		timeout: 90000
	});
	await settled(page, 1500);
}

async function reloadedOnce(
	page: Page,
	loads: { count: number },
	wanted: number,
	label: string
) {
	const until = Date.now() + 30000;
	while (loads.count < wanted && Date.now() < until) await page.waitForTimeout(100);
	await started(page);
	await settled(page, RELOAD_QUIET_MS);
	expect(`${label}: un seul rechargement`, loads.count === wanted, loads.count);
	const left = await page.evaluate(() => sessionStorage.getItem('sandfight.resume'));
	expect(`${label}: etat consomme`, left === null);
}

async function quietFor(page: Page, loads: { count: number }, wanted: number, label: string) {
	await settled(page, RELOAD_QUIET_MS);
	expect(`${label}: aucun rechargement`, loads.count === wanted, loads.count);
}

async function canvasFills(page: Page, label: string) {
	await waitForCanvas(page, BAND_LOST.width, BAND_LOST.height);
	const size = await canvasSize(page);
	expect(
		`${label}: canevas a la taille de la fenetre`,
		size[0] === BAND_LOST.width && size[1] === BAND_LOST.height,
		size
	);
}

async function escape(page: Page) {
	await page.keyboard.press('Escape', { delay: 200 });
}

async function tapUpright(page: Page, session: CDPSession, points: number[][]) {
	for (const [x, y] of points) {
		const at = uprightPoint({ x, y });
		await touch(page, session, at.x, at.y);
	}
}

async function bandReloadsMatch() {
	const { context, page, session, loads } = await bandContext();
	await loaded(page);
	await startMatch(page, session, 'reprise partie');
	expect('reprise partie: un seul chargement au depart', loads.count === 1, loads.count);
	await resize(page, BAND_LOST);
	await reloadedOnce(page, loads, 2, 'reprise partie');
	await canvasFills(page, 'reprise partie');
	await capture(page, 'reprise-bande');
	await quietFor(page, loads, 2, 'bande persistante');
	await resize(page, PORTRAIT);
	expect('retour debout: scene tournee', await waitTurned(page, true));
	await quietFor(page, loads, 2, 'retour debout');
	await resize(page, BAND_LOST);
	await reloadedOnce(page, loads, 3, 'rotation suivante');
	await resize(page, LANDSCAPE);
	expect('reprise partie: toujours en partie', await matchStarted(page));
	await capture(page, 'reprise-partie');
	await quietFor(page, loads, 3, 'vue saine');
	await context.close();
}

async function bandReloadsSetup() {
	const { context, page, session, loads } = await bandContext();
	await loaded(page);
	await tapUpright(page, session, PHONE_PATH_TO_MATCH.slice(0, 2));
	await resize(page, LANDSCAPE);
	await settled(page, 1500);
	const untouched = await page.screenshot({ clip: SETUP_CHOICES_AREA });
	await capture(page, 'locale-defaut');
	await resize(page, PORTRAIT);
	await waitTurned(page, true);
	await settled(page, 700);
	await tapUpright(page, session, [...PHONE_PATH_TO_MATCH.slice(2, 5), PHONE_EMPTY]);
	await resize(page, LANDSCAPE);
	await settled(page, 1500);
	const chosen = await page.screenshot({ clip: SETUP_CHOICES_AREA });
	await capture(page, 'locale-avant');
	await resize(page, PORTRAIT);
	await waitTurned(page, true);
	await settled(page, 700);
	await resize(page, BAND_LOST);
	await reloadedOnce(page, loads, 2, 'reprise locale');
	await resize(page, LANDSCAPE);
	await settled(page, 1500);
	const resumed = await page.screenshot({ clip: SETUP_CHOICES_AREA });
	await capture(page, 'reprise-locale');
	const changed = await differingPixels(page, untouched, chosen);
	const lost = await differingPixels(page, chosen, resumed);
	expect('reprise locale: les choix sont la', lost * 4 < changed, { changed, lost });
	await context.close();
}

async function bandWaitsOffline() {
	const { context, page, session, loads } = await bandContext();
	await loaded(page);
	await tapUpright(page, session, PHONE_PATH_TO_HOST);
	await capture(page, 'salon-avant');
	await resize(page, BAND_LOST);
	await quietFor(page, loads, 1, 'salon hote');
	await capture(page, 'reprise-salon');
	await escape(page);
	await reloadedOnce(page, loads, 2, 'retour du salon');
	await capture(page, 'reprise-retour');
	await context.close();
}

function refuseMarker() {
	const write = Storage.prototype.setItem;
	Storage.prototype.setItem = function (key: string, value: string) {
		if (key === 'sandfight.turned') {
			const probe = window as Probe;
			probe.__refused = (probe.__refused ?? 0) + 1;
			throw new DOMException('refused', 'QuotaExceededError');
		}
		write.call(this, key, value);
	};
}

async function bandWithoutMarker() {
	const { context, page, session, loads } = await bandContext();
	await context.addInitScript(refuseMarker);
	await loaded(page);
	await startMatch(page, session, 'marqueur refuse');
	await resize(page, BAND_LOST);
	await quietFor(page, loads, 1, 'marqueur refuse');
	const state = await page.evaluate(() => ({
		refused: (window as Probe).__refused ?? 0,
		resume: sessionStorage.getItem('sandfight.resume')
	}));
	expect('marqueur refuse: une tentative', state.refused === 1, state.refused);
	expect('marqueur refuse: aucun etat laisse', state.resume === null);
	const before = await page.screenshot();
	await settled(page, 2000);
	const moving = await differingPixels(page, before, await page.screenshot());
	expect('marqueur refuse: le jeu tourne', moving > 0, moving);
	await context.close();
}

async function bandAtArrival() {
	const { context, page, loads } = await bandContext();
	await page.setViewportSize(BAND_LOST);
	await page.goto(`${origin}/play`);
	await reloadedOnce(page, loads, 2, 'arrivee avec bande');
	await context.close();
}

async function rotationWithoutBand() {
	const { context, page, loads } = await bandContext();
	await loaded(page);
	await resize(page, LANDSCAPE);
	await quietFor(page, loads, 1, 'rotation sans bande');
	await context.close();
}

for (const scenario of selected) {
	const start = Date.now();
	try {
		await scenario();
	} catch (error) {
		const message = error instanceof Error ? error.message : String(error);
		failures.push(`${scenario.name}: ${message}`);
		console.log(`ECHEC ${scenario.name}: ${message}`);
		for (const context of browser.contexts()) await context.close();
	}
	console.log(`${scenario.name} : ${((Date.now() - start) / 1000).toFixed(1)} s`);
}

await browser.close();
if (failures.length > 0) {
	console.error(failures.join('\n'));
	process.exit(1);
}
console.log('ok');
