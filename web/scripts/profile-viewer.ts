import { chromium, type Page } from 'playwright';
import { mkdirSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

type Reader = {
	pret: number | null;
	vue: () => { debut: number; duree: number };
	profils: {
		images: { n: number; debut: Float64Array; duree: Uint32Array; travail: Uint32Array };
		portees: { n: number };
	}[];
};

declare global {
	interface Window {
		lecteur: Reader;
	}
}

const BUDGET_NS = 16_666_667;
const READY_LIMIT_MS = 2000;

const [file, shots] = process.argv.slice(2);
if (!file) {
	console.error('usage : bun scripts/profile-viewer.ts <page.html> [<captures>]');
	process.exit(2);
}
if (shots) mkdirSync(shots, { recursive: true });

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || undefined });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
const failures: string[] = [];
const errors: string[] = [];
page.on('console', (message) => {
	if (message.type() === 'error') errors.push(message.text());
});
page.on('pageerror', (error) => errors.push(error.message));

function expect(label: string, ok: boolean, detail: unknown = '') {
	console.log(`${ok ? 'ok' : 'ECHEC'} ${label} ${JSON.stringify(detail)}`);
	if (!ok) failures.push(label);
}

const view = () => page.evaluate(() => window.lecteur.vue());
const panel = () => page.locator('#panneau').innerText();

async function settle() {
	await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
}

async function shot(name: string, target: Page = page) {
	if (!shots) return;
	await settle();
	const stem = basename(file, '.html');
	for (const scheme of ['light', 'dark'] as const) {
		await target.emulateMedia({ colorScheme: scheme });
		await settle();
		await target.screenshot({ path: join(shots, `${stem}-${name}-${scheme}.png`) });
	}
	await target.emulateMedia({ colorScheme: 'light' });
}

async function press(key: string) {
	await page.keyboard.press(key);
	await settle();
}

async function clickIn(selector: string, across: number, down: number) {
	const box = await page.locator(selector).first().boundingBox();
	if (!box) throw new Error(`${selector} is not visible`);
	await page.mouse.click(box.x + box.width * across, box.y + down);
	await settle();
}

async function checkLateFrame() {
	const late = await page.evaluate((budget) => {
		const { travail } = window.lecteur.profils[0].images;
		return travail.some((work) => work > budget);
	}, BUDGET_NS);
	if (!late) return;
	await press('Escape');
	await press('f');
	await press('n');
	const framed = await page.evaluate((budget) => {
		const { n, debut, duree, travail } = window.lecteur.profils[0].images;
		const { debut: from, duree: span } = window.lecteur.vue();
		const centre = from + span / 2;
		for (let i = 0; i < n; i++) {
			if (debut[i] <= centre && centre < debut[i] + duree[i]) {
				return travail[i] > budget && span < duree[i] * 1.2;
			}
		}
		return false;
	}, BUDGET_NS);
	expect('n frames a late image', framed, await view());
	await shot('hors-budget');
}

async function checkFrames() {
	await press('f');
	const before = await view();
	await clickIn('.frise', 0.6, 48);
	const after = await view();
	expect('a click on the frame strip moves the window', after.duree < before.duree, after);
	await clickIn('.pistes', 0.6, 30);
	expect('a click on a span fills the panel', (await panel()).includes('Toutes les portées'));
	await shot('image');
	await page.locator('.pistes').first().focus();
	const chosen = await panel();
	await press('ArrowDown');
	expect('arrow down walks the spans of the image', (await panel()) !== chosen);
}

async function checkTable() {
	await press('f');
	await press('t');
	const table = page.locator('.tableau').first();
	expect('t shows the table', await table.isVisible());
	if (await page.evaluate(() => window.lecteur.profils[0].images.n > 0)) {
		const parts = await table.locator('tr[data-niveau="1"]').evaluateAll((rows) =>
			rows.map((row) => Number(row.getAttribute('data-part')))
		);
		const total = parts.reduce((sum, part) => sum + part, 0) * 100;
		const shown = await table.locator('.expliquee').innerText();
		const explained = Number(shown.replace(/[^\d,]/g, '').replace(',', '.'));
		expect('first level shares add up to the explained share', Math.abs(total - explained) <= 0.2, {
			total,
			explained
		});
	}
	await shot('tableau');
	await page.locator('#copier').click();
	await settle();
	const text = await page.locator('#copie').inputValue();
	expect('the report is written in the text area', text.split('\n').length > 5, text.split('\n', 4));
	await press('t');
}

try {
	await page.goto(pathToFileURL(resolve(file)).href);
	await page.waitForFunction(() => window.lecteur?.pret !== null, null, { timeout: 60_000 });
	const ready = await page.evaluate(() => window.lecteur.pret ?? Infinity);
	expect('ready in less than 2 s', ready < READY_LIMIT_MS, `${Math.round(ready)} ms`);
	await shot('entiere');
	if (await page.evaluate(() => window.lecteur.profils[0].images.n > 0)) {
		await checkFrames();
		await checkLateFrame();
	}
	await checkTable();
	await page.setViewportSize({ width: 800, height: 900 });
	await shot('etroit');
	expect('no console error', errors.length === 0, errors);
} finally {
	await browser.close();
}

if (failures.length) {
	console.error(`${failures.length} failed`);
	process.exit(1);
}
console.log('ok');
