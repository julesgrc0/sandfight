import { chromium } from 'playwright';
import { mkdirSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

type Reader = {
	pret: number | null;
	vue: () => { debut: number; duree: number };
	profils: {
		images: { n: number; debut: Float64Array; duree: Uint32Array; travail: Uint32Array };
		intervalles: { debut: Float64Array; duree: Float64Array };
		groupes: { intervalles: number[][] }[];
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
const INTERVAL_LINES = 8;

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

async function shot(name: string, pointer: 'away' | 'kept' = 'away') {
	if (!shots) return;
	if (pointer === 'away') await page.mouse.move(0, 0);
	await settle();
	const stem = basename(file, '.html');
	for (const scheme of ['light', 'dark'] as const) {
		await page.emulateMedia({ colorScheme: scheme });
		await settle();
		await page.screenshot({ path: join(shots, `${stem}-${name}-${scheme}.png`) });
	}
	await page.emulateMedia({ colorScheme: 'light' });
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

async function hover(selector: string, across: number, down: number) {
	const box = await page.locator(selector).first().boundingBox();
	if (!box) throw new Error(`${selector} is not visible`);
	await page.mouse.move(box.x + box.width * across, box.y + down);
	await settle();
}

async function wheel(deltaX: number, deltaY: number, events: number) {
	for (let event = 0; event < events; event++) await page.mouse.wheel(deltaX, deltaY);
	await page.waitForTimeout(200);
}

async function checkWheel() {
	await press('f');
	await hover('.pistes', 0.6, 30);
	const before = await view();
	await wheel(0, -4, 30);
	const zoomed = await view();
	const factor = before.duree / zoomed.duree;
	expect('a small trackpad gesture zooms gently', factor > 1.1 && factor < 2, factor);
	await wheel(40, 0, 1);
	const panned = await view();
	expect(
		'a horizontal gesture pans without zooming',
		panned.duree === zoomed.duree && panned.debut > zoomed.debut,
		panned
	);
}

async function checkIntervalLines() {
	const { overlaps, clashes } = await page.evaluate((limit) => {
		const { groupes, intervalles } = window.lecteur.profils[0];
		let overlaps = 0;
		let clashes = 0;
		for (const groupe of groupes) {
			const placed = groupe.intervalles.flatMap((line, rank) =>
				line.map((i) => ({
					rank,
					from: intervalles.debut[i],
					to: intervalles.debut[i] + intervalles.duree[i]
				}))
			);
			placed.forEach((one, index) => {
				for (const other of placed.slice(index + 1)) {
					if (one.from >= other.to || other.from >= one.to) continue;
					overlaps += 1;
					if (one.rank === other.rank && one.rank < limit - 1) clashes += 1;
				}
			});
		}
		return { overlaps, clashes };
	}, INTERVAL_LINES);
	expect('overlapping intervals sit on different lines', clashes === 0, { overlaps, clashes });
}

async function checkTooltip() {
	await hover('.pistes', 0.6, 30);
	const tooltip = page.locator('#bulle');
	expect('hovering a span shows a tooltip', await tooltip.isVisible());
	await shot('bulle', 'kept');
	await press('+');
	expect('a change of view hides the tooltip', await tooltip.isHidden());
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
	await checkTooltip();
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
	const announced = await page.locator('#copier').innerText();
	expect('the copy button says what happened', /^(Rapport copié|Copie refusée)/.test(announced), announced);
	const text = await page.locator('#copie').inputValue();
	expect('the report is written in the text area', text.split('\n').length > 5, text.split('\n', 4));
	await press('t');
}

try {
	await page.goto(pathToFileURL(resolve(file)).href);
	await page.waitForFunction(() => typeof window.lecteur?.pret === 'number', null, {
		timeout: 60_000
	});
	const ready = await page.evaluate(() => window.lecteur.pret ?? Infinity);
	expect('ready in less than 2 s', ready < READY_LIMIT_MS, `${Math.round(ready)} ms`);
	await shot('entiere');
	if (await page.evaluate(() => window.lecteur.profils[0].images.n > 0)) {
		await checkFrames();
		await checkLateFrame();
	}
	await checkWheel();
	await checkIntervalLines();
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
