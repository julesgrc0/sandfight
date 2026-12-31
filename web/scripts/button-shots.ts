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
	const path = join(folder, 'rapport.json');
	writeFileSync(path, `${JSON.stringify(report, null, '\t')}\n`);
	console.log(path);
	return report.filter(({ muet }) => muet).map(({ bouton }) => `bouton muet : ${bouton}`);
}
