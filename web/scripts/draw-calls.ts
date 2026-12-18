import { chromium } from 'playwright';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';

type FrameCounts = [draws: number, textures: number, programs: number];

interface Probe {
	frames: FrameCounts[];
	current: FrameCounts;
}

declare global {
	interface Window {
		__probe: Probe;
	}
}

const origin = process.env.E2E_URL ?? 'http://localhost:4173';
const matchSeconds = Number(process.env.STRESS_SECONDS ?? 60);
const menuSeconds = Number(process.env.MENU_SECONDS ?? 6);
const warmupFrames = Number(process.env.WARMUP_FRAMES ?? 120);
const shotsDirectory = process.env.SHOTS_DIR ?? join(import.meta.dirname, '../../.superpowers/shots/PERF');

mkdirSync(shotsDirectory, { recursive: true });

const browser = await chromium.launch({
	args: ['--autoplay-policy=no-user-gesture-required', '--use-gl=angle', '--use-angle=swiftshader']
});
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });

await page.addInitScript(() => {
	const probe: Probe = { frames: [], current: [0, 0, 0] };
	window.__probe = probe;
	const wrap = (prototype: object, name: string, slot: 0 | 1 | 2) => {
		const original = (prototype as Record<string, (...args: unknown[]) => unknown>)[name];
		if (typeof original !== 'function') return;
		(prototype as Record<string, unknown>)[name] = function (this: unknown, ...args: unknown[]) {
			probe.current[slot] += 1;
			return original.apply(this, args);
		};
	};
	for (const context of [WebGLRenderingContext, WebGL2RenderingContext]) {
		for (const name of ['drawArrays', 'drawElements', 'drawArraysInstanced', 'drawElementsInstanced']) {
			wrap(context.prototype, name, 0);
		}
		wrap(context.prototype, 'bindTexture', 1);
		wrap(context.prototype, 'useProgram', 2);
	}
	const request = window.requestAnimationFrame.bind(window);
	window.requestAnimationFrame = (callback: FrameRequestCallback) =>
		request((time: number) => {
			probe.frames.push(probe.current);
			probe.current = [0, 0, 0];
			callback(time);
		});
});

function summary(values: number[]) {
	const ordered = [...values].sort((a, b) => a - b);
	const mean = ordered.reduce((sum, value) => sum + value, 0) / Math.max(ordered.length, 1);
	const rank = (fraction: number) =>
		ordered[Math.min(ordered.length - 1, Math.max(0, Math.ceil(fraction * ordered.length) - 1))] ?? 0;
	return {
		mean: Number(mean.toFixed(1)),
		p95: rank(0.95),
		max: ordered[ordered.length - 1] ?? 0
	};
}

async function load(path: string) {
	await page.goto(`${origin}${path}`);
	await page.waitForSelector('canvas#canvas');
	await page.waitForFunction(() => document.querySelector('progress') === null, null, {
		timeout: 120000
	});
	await page.mouse.click(640, 360);
}

async function collect(seconds: number, label: string, shots: number[]) {
	await page.evaluate(() => {
		window.__probe.frames.length = 0;
	});
	const started = Date.now();
	for (const moment of shots) {
		const wait = moment * 1000 - (Date.now() - started);
		if (wait > 0) await page.waitForTimeout(wait);
		await page.screenshot({ path: join(shotsDirectory, `${label}-${moment}s.png`) });
	}
	const remaining = seconds * 1000 - (Date.now() - started);
	if (remaining > 0) await page.waitForTimeout(remaining);
	const frames = await page.evaluate(() => window.__probe.frames.slice());
	const kept = frames.slice(warmupFrames);
	return {
		scenario: label,
		frames: kept.length,
		draws: summary(kept.map((frame) => frame[0])),
		textureBinds: summary(kept.map((frame) => frame[1])),
		programSwitches: summary(kept.map((frame) => frame[2]))
	};
}

const results = [];

await load('/play');
await page.waitForTimeout(2000);
results.push(await collect(menuSeconds, 'accueil', [menuSeconds - 1]));

await page.keyboard.press('Enter');
await page.waitForTimeout(1000);
results.push(await collect(menuSeconds, 'menu-jouer', [menuSeconds - 1]));

await load('/play?stress');
await page.waitForTimeout(3000);
results.push(await collect(matchSeconds, 'partie-bots', [10, 30, matchSeconds - 2]));

await browser.close();
console.log(JSON.stringify(results, null, 2));
