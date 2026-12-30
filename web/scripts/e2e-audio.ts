import { chromium } from 'playwright';

const origin = process.env.E2E_URL ?? 'http://localhost:4173';
const AT = [{ x: 420, y: 330 }];

const browser = await chromium.launch({
	executablePath: process.env.CHROMIUM_PATH || undefined,
	args: ['--autoplay-policy=user-gesture-required', '--use-gl=angle', '--use-angle=swiftshader']
});
const context = await browser.newContext({
	locale: 'fr-FR',
	viewport: { width: 844, height: 390 },
	hasTouch: true,
	isMobile: true,
	serviceWorkers: 'block'
});
const page = await context.newPage();
const session = await context.newCDPSession(page);
const failures: string[] = [];
const pageErrors: string[] = [];
page.on('pageerror', (error) => pageErrors.push(error.message));

await page.addInitScript(() => {
	const Original = window.AudioContext;
	const seen: AudioContext[] = [];
	(window as unknown as { __contexts: AudioContext[] }).__contexts = seen;
	window.AudioContext = class extends Original {
		constructor(options?: AudioContextOptions) {
			super(options);
			seen.push(this);
		}
	};
});

async function states(): Promise<string[]> {
	return page.evaluate(() =>
		(window as unknown as { __contexts: AudioContext[] }).__contexts.map((entry) => entry.state)
	);
}

async function suspendAll() {
	await page.evaluate(() =>
		Promise.all(
			(window as unknown as { __contexts: AudioContext[] }).__contexts
				.filter((entry) => entry.state !== 'closed')
				.map((entry) => entry.suspend())
		)
	);
	await page.waitForTimeout(200);
}

async function touch(type: 'touchEnd' | 'touchCancel') {
	await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: AT });
	await page.waitForTimeout(80);
	await session.send('Input.dispatchTouchEvent', { type, touchPoints: [] });
	await page.waitForTimeout(800);
}

function expect(label: string, ok: boolean, seen: string[]) {
	console.log(`${ok ? 'ok  ' : 'FAIL'} ${label}: ${seen.join(',')}`);
	if (!ok) failures.push(`${label}: ${seen.join(',')}`);
}

const live = (seen: string[]) => seen.filter((state) => state !== 'closed');
const allRunning = (seen: string[]) => live(seen).length > 0 && live(seen).every((s) => s === 'running');

await page.goto(`${origin}/play`);
await page.waitForSelector('canvas#canvas');
await page.waitForFunction(() => document.querySelector('progress') === null, null, {
	timeout: 90000
});
await page.waitForTimeout(1500);

await touch('touchEnd');
expect('un toucher lance le son', allRunning(await states()), await states());

for (let index = 0; index < 3; index++) await touch('touchCancel');
expect('trois touchers annules ne coupent rien', allRunning(await states()), await states());

await suspendAll();
expect('interruption', live(await states()).every((s) => s === 'suspended'), await states());

await touch('touchCancel');
console.log(`info toucher annule apres interruption: ${(await states()).join(',')}`);

await suspendAll();
await touch('touchEnd');
expect('toucher normal apres interruption', allRunning(await states()), await states());

await suspendAll();
await page.keyboard.press('Space');
await page.waitForTimeout(800);
expect('touche du clavier apres interruption', allRunning(await states()), await states());

await page.evaluate(() => {
	const extra = new AudioContext();
	return extra.close();
});
await suspendAll();
await touch('touchEnd');
const closed = await states();
expect('contextes closed ignores', closed.includes('closed') && allRunning(closed), closed);

if (pageErrors.length > 0) failures.push(`page errors: ${pageErrors.slice(0, 3).join(' | ')}`);

await browser.close();
if (failures.length > 0) {
	console.error(failures.join('\n'));
	process.exit(1);
}
console.log('ok');
