import { chromium, type CDPSession, type Page } from 'playwright';

const origin = process.env.E2E_URL ?? 'http://localhost:4173';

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
const ASK = 'Tournez votre appareil';
const LOADING = 'Chargement';

type Probe = Window & {
	__marker?: boolean;
	__widths?: number;
	__fields?: { value: string }[];
	__keys?: number;
};

const shots = process.env.E2E_SHOTS;
const PHONE_PATH_TO_JOIN = [
	[420, 163],
	[420, 195],
	[420, 227]
];
const CODE_FIELD = { x: 422, y: 111 };
const NAME_FIELD = { x: 422, y: 199 };
const PHONE_BACK = { x: 522, y: 327 };
const BACKGROUND = { x: 60, y: 200 };
const CODE_TEXT_AREA = { x: 230, y: 91, width: 384, height: 40 };
const DESKTOP_PATH_TO_JOIN = [
	[640, 343],
	[640, 375],
	[640, 393]
];
const DESKTOP_CODE_FIELD = { x: 640, y: 310 };
const DESKTOP_TEXT_AREA = { x: 448, y: 296, width: 384, height: 28 };
const LINK = 'https://sandfight.example/play#join=K7Q2PX';
const DESKTOP_PATH_TO_SANDBOX = [
	[640, 343],
	[640, 418]
];
const PAUSE_SIMULATION = { x: 62, y: 514 };
const TERRAIN_AREA = { x: 380, y: 400, width: 800, height: 110 };
const DRAG_FROM = { x: 900, y: 650 };
const DRAG_TO = { x: 750, y: 650 };
const OUTSIDE = { x: 1230, y: 660 };
const MOVE_AFTER = { x: 600, y: 650 };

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

async function rotate(page: Page, label: string) {
	await page.evaluate(() => {
		(window as Probe).__widths = 0;
	});
	const start = Date.now();
	await resize(page, LANDSCAPE);
	const gone = await page
		.waitForFunction((text) => !document.body.innerText.includes(text), ASK, { timeout: 10000 })
		.then(() => true)
		.catch(() => false);
	expect(`${label}: demande disparue`, gone, Date.now() - start);
	await page.waitForTimeout(700);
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
	expect('portrait: pas de demande pendant le chargement', !(await shows(page, ASK)));
	release();
	await page.getByText(ASK).waitFor({ timeout: 90000 });
	expect('portrait: chargement parti', !(await shows(page, LOADING)));
	await waitForCanvas(page, 844, 390);
	const size = await canvasSize(page);
	expect('portrait: canevas deja en 844x390', size[0] === 844 && size[1] === 390, size);
	await page.evaluate(() => {
		(window as Probe).__marker = true;
		new MutationObserver((records) => {
			(window as Probe).__widths = ((window as Probe).__widths ?? 0) + records.length;
		}).observe(document.querySelector('#canvas')!, { attributeFilter: ['width'] });
	});

	await rotate(page, 'rotation');
	await resize(page, PORTRAIT);
	await page.getByText(ASK).waitFor({ timeout: 10000 });
	await page.waitForTimeout(700);
	const upright = await canvasSize(page);
	expect('retour en portrait: canevas garde', upright[0] === 844 && upright[1] === 390, upright);
	await rotate(page, 'seconde rotation');

	await page.evaluate(() => {
		const field = document.createElement('input');
		field.id = 'e2e-field';
		document.body.appendChild(field);
		field.focus();
	});
	await resize(page, { width: 390, height: 200 });
	await resize(page, { width: 390, height: 500 });
	await page.waitForTimeout(700);
	const typing = await canvasSize(page);
	expect('saisie: canevas inchange', typing[0] === 844 && typing[1] === 390, typing);
	expect('saisie: pas de demande de rotation', !(await shows(page, ASK)));
	await page.evaluate(() => document.querySelector<HTMLElement>('#e2e-field')!.blur());
	await page.getByText(ASK).waitFor({ timeout: 10000 });
	expect('saisie finie: la page suit de nouveau', await shows(page, ASK));
	await context.close();
}

async function nearlySquare() {
	const context = await browser.newContext({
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
	expect('presque carre: pas de demande de rotation', !(await shows(page, ASK)));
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
		await page.waitForTimeout(700);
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

async function touch(page: Page, session: CDPSession, x: number, y: number) {
	await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
	await page.waitForTimeout(150);
	await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
	await page.waitForTimeout(900);
}

async function loaded(page: Page) {
	await page.goto(`${origin}/play`);
	await page.waitForFunction(() => document.querySelector('progress') === null, null, {
		timeout: 90000
	});
	await page.waitForTimeout(1500);
}

async function click(page: Page, x: number, y: number) {
	await page.mouse.move(x, y);
	await page.waitForTimeout(200);
	await page.mouse.down();
	await page.waitForTimeout(150);
	await page.mouse.up();
	await page.waitForTimeout(900);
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
	await page.waitForTimeout(300);
	const filled = await page.screenshot({ clip: CODE_TEXT_AREA });
	if (shots) await page.screenshot({ path: `${shots}/clavier-apres.png` });
	const changed = await differingPixels(page, empty, filled);
	expect('telephone: la saisie est dessinee dans le champ', changed > 40, changed);
	const keys = await page.evaluate(() => (window as Probe).__keys);
	expect('telephone: aucune touche ne passe au jeu', keys === 0, keys);

	await page.evaluate((link) => navigator.clipboard.writeText(link), LINK);
	await page.keyboard.press('Control+A');
	await page.keyboard.press('Control+V');
	const pasted = await gameValue(page, 0, LINK);
	expect('telephone: lien colle en entier', pasted === LINK, pasted);
	await page.keyboard.press('Enter');
	await page.waitForTimeout(300);
	const holder = await page.evaluate(() => document.activeElement?.id ?? '');
	expect('telephone: Entree rend le focus au canevas', holder === 'canvas', holder);
	expect('telephone: valeur gardee apres Entree', (await gameValue(page, 0, LINK)) === LINK);

	await touch(page, session, NAME_FIELD.x, NAME_FIELD.y);
	await page.keyboard.press('Control+A');
	await page.keyboard.type('é'.repeat(20));
	const name = await gameValue(page, 1, 'é'.repeat(16));
	expect('telephone: nom limite a 32 octets', name === 'é'.repeat(16), name);

	await resize(page, { width: LANDSCAPE.width, height: 200 });
	await page.waitForTimeout(700);
	const size = await canvasSize(page);
	expect('clavier ouvert: canevas inchange', size[0] === 844 && size[1] === 390, size);
	const bottom = await page.evaluate(
		() => document.activeElement!.getBoundingClientRect().bottom
	);
	expect('clavier ouvert: champ visible', bottom <= 200, bottom);
	expect('clavier ouvert: pas de demande de rotation', !(await shows(page, ASK)));
	await resize(page, LANDSCAPE);
	await page.waitForTimeout(700);
	const rested = await page.evaluate(() => document.activeElement!.getBoundingClientRect().top);
	expect('clavier ferme: scene revenue en place', rested === 171, rested);
	await page.keyboard.press('Enter');
	await page.waitForTimeout(300);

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

async function desktopRelease() {
	const context = await browser.newContext({
		viewport: { width: 1280, height: 720 },
		serviceWorkers: 'block'
	});
	const page = await context.newPage();
	await loaded(page);
	for (const [x, y] of DESKTOP_PATH_TO_SANDBOX) await click(page, x, y);
	await click(page, PAUSE_SIMULATION.x, PAUSE_SIMULATION.y);
	const terrain = () => page.screenshot({ clip: TERRAIN_AREA });
	const settle = () => page.waitForTimeout(900);

	await page.mouse.move(DRAG_FROM.x, DRAG_FROM.y);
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
		viewport: { width: 1280, height: 720 },
		serviceWorkers: 'block'
	});
	const page = await context.newPage();
	await loaded(page);
	for (const [x, y] of DESKTOP_PATH_TO_JOIN) await click(page, x, y);
	await click(page, DESKTOP_CODE_FIELD.x, DESKTOP_CODE_FIELD.y);
	const empty = await page.screenshot({ clip: DESKTOP_TEXT_AREA });
	await page.keyboard.type('sable', { delay: 80 });
	await page.waitForTimeout(500);
	const filled = await page.screenshot({ clip: DESKTOP_TEXT_AREA });
	const changed = await differingPixels(page, empty, filled);
	expect('bureau: raygui garde la saisie', changed > 40, changed);
	expect('bureau: aucun champ natif', (await inputCount(page)) === 0);
	await context.close();
}

await phone();
await nearlySquare();
await desktop();
await desktopRelease();
await phoneKeyboard();
await desktopFields();

await browser.close();
if (failures.length > 0) {
	console.error(failures.join('\n'));
	process.exit(1);
}
console.log('ok');
