import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Browser } from 'playwright';
import { film, measure, openButtons, targets, type Measure, type Screen } from './button-presses';
import { decode, encode } from './game-frames';
import { sheet } from './shot-sheet';

export async function buttonShots(
	browser: Browser,
	origin: string,
	out: string,
	screen: Screen
): Promise<string[]> {
	const folder = join(out, 'appuis');
	rmSync(folder, { recursive: true, force: true });
	mkdirSync(folder, { recursive: true });
	const still = await openButtons(browser, origin, 'mission', screen);
	const all = await targets(still);
	const control = await film(still);
	await still.close();
	const report: Measure[] = [];
	for (const target of all) {
		const page = await openButtons(browser, origin, 'mission', screen);
		const pressed = await film(page, target.point);
		await page.close();
		report.push(measure(control, pressed, target, all));
		const line = [pressed.before, pressed.during, pressed.after].map((png) => decode(png));
		const path = join(folder, `${target.name}.png`);
		writeFileSync(path, encode(sheet(line, line.length)));
		console.log(path);
	}
	console.log(await fineAimShot(browser, origin, folder, screen));
	const path = join(folder, 'rapport.json');
	writeFileSync(path, `${JSON.stringify(report, null, '\t')}\n`);
	console.log(path);
	return report.filter(({ muet }) => muet).map(({ bouton }) => `bouton muet : ${bouton}`);
}

const RING_HALF_FRAMES = 16;
const HOLD_FRAMES = 40;
const SETTLE_FRAMES = 20;

async function fineAimShot(
	browser: Browser,
	origin: string,
	folder: string,
	screen: Screen
): Promise<string> {
	const page = await openButtons(browser, origin, 'mission', screen);
	const arm = (await targets(page)).find(({ name }) => name === 'arme')!.point;
	const press = async (frames: number) => {
		await page.fingers('touchStart', [arm]);
		await page.step(frames);
	};
	const release = async () => {
		await page.lift();
		await page.step(SETTLE_FRAMES);
		return (await page.picture('visee-fine')).png;
	};
	await press(RING_HALF_FRAMES);
	const half = (await page.picture('a-mi-cercle')).png;
	await page.step(HOLD_FRAMES);
	const lit = await release();
	await press(HOLD_FRAMES);
	const off = await release();
	await page.close();
	const line = [half, lit, off].map((png) => decode(png));
	const path = join(folder, 'visee-fine.png');
	writeFileSync(path, encode(sheet(line, line.length)));
	return path;
}
