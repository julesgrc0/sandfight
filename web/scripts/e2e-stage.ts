import { chromium, type Page } from 'playwright';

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

type Probe = Window & { __marker?: boolean; __widths?: number };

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
	await page.setViewportSize(LANDSCAPE);
	const gone = await page
		.waitForFunction((text) => !document.body.innerText.includes(text), ASK, { timeout: 500 })
		.then(() => true)
		.catch(() => false);
	expect(`${label}: demande disparue en moins de 500 ms`, gone, Date.now() - start);
	await page.waitForTimeout(700);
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
	await page.setViewportSize(PORTRAIT);
	await page.getByText(ASK).waitFor({ timeout: 2000 });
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
	await page.setViewportSize({ width: 390, height: 200 });
	await page.setViewportSize({ width: 390, height: 500 });
	await page.waitForTimeout(700);
	const typing = await canvasSize(page);
	expect('saisie: canevas inchange', typing[0] === 844 && typing[1] === 390, typing);
	expect('saisie: pas de demande de rotation', !(await shows(page, ASK)));
	await page.evaluate(() => document.querySelector<HTMLElement>('#e2e-field')!.blur());
	await page.getByText(ASK).waitFor({ timeout: 2000 });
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
		await page.setViewportSize({ width, height });
		await waitForCanvas(page, width, height);
		await page.waitForTimeout(700);
		const size = await canvasSize(page);
		expect(`bureau ${width}x${height}: canevas`, size[0] === width && size[1] === height, size);
		const grey = await greyEdgePixels(page);
		expect(`bureau ${width}x${height}: bords sans gris`, grey === 0, grey);
	}
	await context.close();
}

await phone();
await nearlySquare();
await desktop();

await browser.close();
if (failures.length > 0) {
	console.error(failures.join('\n'));
	process.exit(1);
}
console.log('ok');
