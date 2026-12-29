import { chromium, type Browser, type Page } from 'playwright';
import { join } from 'node:path';

const [folder, file, query] = process.argv.slice(2);
if (!folder || !file || !query) {
	console.error('usage : bun scripts/profile-record.ts <dossier> <fichier> <requête>');
	process.exit(2);
}

const GESTURE_KEY = 'k';
const GESTURE_SEED = 1;
const GESTURE_MIN_MS = 90;
const GESTURE_SPAN_MS = 120;

const seconds = Number(new URLSearchParams(query).get('profile'));
const limit = (4 * seconds + 90) * 1000;

const PAGE = `<!doctype html>
<html lang="fr">
<head>
<meta charset="utf-8">
<link rel="icon" href="data:,">
<title>Sand Fight : profil</title>
<style>
body { margin: 0; background: #000; }
canvas { display: block; width: 1280px; height: 720px; outline: none; image-rendering: pixelated; }
</style>
</head>
<body>
<canvas id="canvas" tabindex="-1" oncontextmenu="event.preventDefault()"></canvas>
<script>
const canvas = document.getElementById('canvas');
window.Module = {
	canvas,
	print: (text) => console.log(text),
	printErr: (text) => console.error(text),
	setStatus: () => {},
	postRun: [() => canvas.focus()],
	onAbort: (what) => console.error('profil : erreur : ' + what)
};
</script>
<script src="sandfight.js" onerror="console.error('profil : erreur : sandfight.js introuvable')"></script>
</body>
</html>
`;

const FILES: Record<string, string> = {
	'/sandfight.js': 'text/javascript',
	'/sandfight.wasm': 'application/wasm'
};

const ISOLATION = {
	'Cross-Origin-Opener-Policy': 'same-origin',
	'Cross-Origin-Embedder-Policy': 'require-corp'
};

const server = Bun.serve({
	hostname: '127.0.0.1',
	port: 0,
	fetch(request: Request) {
		const { pathname } = new URL(request.url);
		if (pathname === '/') {
			return new Response(PAGE, {
				headers: { ...ISOLATION, 'Content-Type': 'text/html; charset=utf-8' }
			});
		}
		const type = FILES[pathname];
		if (!type) return new Response('introuvable', { status: 404, headers: ISOLATION });
		return new Response(Bun.file(join(folder, pathname)), {
			headers: { ...ISOLATION, 'Content-Type': type }
		});
	}
});

async function gesture(page: Page, done: () => boolean) {
	let state = GESTURE_SEED;
	while (!done()) {
		state = (state * 48271) % 2147483647;
		await page.waitForTimeout(GESTURE_MIN_MS + (state % (GESTURE_SPAN_MS + 1)));
		await page.keyboard.press(GESTURE_KEY);
	}
}

let browser: Browser | undefined;

try {
	browser = await chromium.launch({
		executablePath: process.env.CHROMIUM_PATH || undefined,
		args: ['--autoplay-policy=no-user-gesture-required', '--use-gl=angle', '--use-angle=swiftshader']
	});
	const page = await browser.newPage({ locale: 'fr-FR', viewport: { width: 1280, height: 720 } });
	const failed = new Promise<never>((_, reject) => {
		page.on('console', (message) => {
			const text = message.text();
			if (text.startsWith('profil : erreur')) reject(new Error(text));
			else if (text.startsWith('profil : ')) console.log(text);
		});
		page.on('pageerror', (error) => reject(error));
		page.on('crash', () => reject(new Error('la page a planté')));
	});
	const recorded = async () => {
		const download = page.waitForEvent('download', { timeout: limit });
		download.catch(() => {});
		await page.goto(`http://127.0.0.1:${server.port}/?${query}`);
		if (await page.evaluate(() => crossOriginIsolated)) console.log('isolée : oui');
		let saved = false;
		const gestures = gesture(page, () => saved).catch(() => {});
		const received = await download;
		saved = true;
		await gestures;
		await received.saveAs(file);
	};
	await Promise.race([recorded(), failed]);
} catch (error) {
	console.error(error instanceof Error ? error.message : String(error));
	process.exitCode = 1;
} finally {
	await browser?.close();
	server.stop(true);
}
