import { chromium } from 'playwright';

const origin = process.env.E2E_URL ?? 'http://localhost:4173';

const browser = await chromium.launch({
	executablePath: process.env.CHROMIUM_PATH || undefined,
	args: ['--autoplay-policy=no-user-gesture-required', '--use-gl=angle', '--use-angle=swiftshader']
});
const page = await browser.newPage({ viewport: { width: 844, height: 390 } });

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

const failures: string[] = [];

async function runningContexts(): Promise<number> {
	return page.evaluate(
		() =>
			(window as unknown as { __contexts: AudioContext[] }).__contexts.filter(
				(context) => context.state === 'running'
			).length
	);
}

async function startGame() {
	await page.goto(`${origin}/play`);
	await page.waitForSelector('canvas#canvas');
	await page.waitForFunction(() => document.querySelector('progress') === null, null, {
		timeout: 60000
	});
	await page.mouse.click(400, 200);
	await page.waitForTimeout(1500);
	if ((await runningContexts()) === 0) failures.push('no running AudioContext while playing');
}

async function expectStopped(label: string) {
	await page.waitForTimeout(1000);
	const moduleDefined = await page.evaluate(() => 'Module' in window && window.Module !== undefined);
	const contexts = await page.evaluate(
		() => (window as unknown as { __contexts?: AudioContext[] }).__contexts ?? []
	);
	const running = await page.evaluate(
		() =>
			((window as unknown as { __contexts?: AudioContext[] }).__contexts ?? []).filter(
				(context) => context.state === 'running'
			).length
	);
	if (moduleDefined) failures.push(`${label}: window.Module still defined`);
	if (running > 0) failures.push(`${label}: ${running} AudioContext still running`);
	console.log(`${label}: module=${moduleDefined} running=${running} seen=${contexts.length}`);
}

await startGame();
await page.evaluate(() => window.sandfightQuit?.());
await page.waitForURL(`${origin}/`);
await expectStopped('quit button');

await startGame();
await page.evaluate(() => {
	const link = document.createElement('a');
	link.href = '/';
	document.body.appendChild(link);
	link.click();
});
await page.waitForURL(`${origin}/`);
await expectStopped('link');

await page.goto(`${origin}/`);
await page.goto(`${origin}/play`);
await page.waitForSelector('canvas#canvas');
await page.waitForFunction(() => document.querySelector('progress') === null, null, {
	timeout: 60000
});
await page.mouse.click(400, 200);
await page.waitForTimeout(1500);
await page.goBack();
await page.waitForURL(`${origin}/`);
await expectStopped('history back');

await browser.close();
if (failures.length > 0) {
	console.error(failures.join('\n'));
	process.exit(1);
}
console.log('ok');
