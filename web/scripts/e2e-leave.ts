import { chromium } from 'playwright';

const origin = process.env.E2E_URL ?? 'http://localhost:4173';

const browser = await chromium.launch({
	executablePath: process.env.CHROMIUM_PATH || undefined,
	args: ['--autoplay-policy=no-user-gesture-required', '--use-gl=angle', '--use-angle=swiftshader']
});
const page = await browser.newPage({ locale: 'fr-FR', viewport: { width: 844, height: 390 } });

await page.addInitScript(() => {
	const Original = window.AudioContext;
	const seen: AudioContext[] = [];
	(window as unknown as { __contexts: AudioContext[] }).__contexts = seen;
	const token = `${performance.timeOrigin}-${Math.random()}`;
	(window as unknown as { __token: string }).__token = token;
	const running = () => seen.filter((context) => context.state === 'running').length;
	window.addEventListener('pagehide', (event) => {
		if (seen.length === 0) return;
		sessionStorage.setItem(
			'e2e-left',
			JSON.stringify({ token, persisted: event.persisted, running: running() })
		);
	});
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

async function startGame(): Promise<string> {
	await page.goto(`${origin}/play`);
	await page.waitForSelector('canvas#canvas');
	await page.waitForFunction(() => document.querySelector('progress') === null, null, {
		timeout: 60000
	});
	await page.mouse.click(400, 200);
	await page.waitForTimeout(1500);
	if ((await runningContexts()) === 0) failures.push('no running AudioContext while playing');
	return page.evaluate(() => {
		sessionStorage.removeItem('e2e-left');
		return (window as unknown as { __token: string }).__token;
	});
}

async function expectStopped(label: string, playing: string) {
	await page.waitForTimeout(1000);
	const state = await page.evaluate(() => ({
		token: (window as unknown as { __token: string }).__token,
		module: 'Module' in window && window.Module !== undefined,
		left: JSON.parse(sessionStorage.getItem('e2e-left') ?? 'null') as {
			token: string;
			persisted: boolean;
			running: number;
		} | null
	}));
	const running = await runningContexts();
	const sameDocument = state.token === playing;
	const unloaded = state.left?.token === playing && !state.left.persisted;
	if (state.module) failures.push(`${label}: window.Module still defined`);
	if (running > 0) failures.push(`${label}: ${running} AudioContext still running`);
	if (!sameDocument && !unloaded) failures.push(`${label}: the playing document was kept alive`);
	console.log(
		`${label}: module=${state.module} running=${running} sameDocument=${sameDocument} left=${JSON.stringify(state.left)}`
	);
}

const beforeQuit = await startGame();
await page.evaluate(() => window.sandfightQuit?.());
await page.waitForURL(`${origin}/`);
await expectStopped('quit button', beforeQuit);

const beforeLink = await startGame();
await page.evaluate(() => {
	const link = document.createElement('a');
	link.href = '/';
	document.body.appendChild(link);
	link.click();
});
await page.waitForURL(`${origin}/`);
await expectStopped('link', beforeLink);

await page.goto(`${origin}/`);
const beforeBack = await startGame();
await page.goBack();
await page.waitForURL(`${origin}/`);
await expectStopped('history back', beforeBack);

await browser.close();
if (failures.length > 0) {
	console.error(failures.join('\n'));
	process.exit(1);
}
console.log('ok');
