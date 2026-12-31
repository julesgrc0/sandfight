import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Browser } from 'playwright';
import { decode, encode, GamePage, type Size } from './game-frames';
import { label, paste, sheet } from './shot-sheet';

const SHEET_COLUMNS = 2;
const SHEET_LEVELS = 6;
const SHOWN_AFTER_FRAMES = 90;
const LIST_FRAMES = 10;
const DEFAULT_SCREEN = { width: 960, height: 540 };

export type LevelOptions = {
	out: string;
	screen: Size | undefined;
	touch: boolean;
	after: number | undefined;
};

export async function listedNames(browser: Browser, origin: string, key: string) {
	const page = await GamePage.open(browser, origin, { query: `?${key}=liste` });
	await page.step(LIST_FRAMES);
	const line = page.logs.find((text) => text.startsWith(`${key} : nom inconnu`));
	await page.close();
	if (!line) throw new Error('liste des scènes introuvable : construire avec cargo xtask site');
	return line.slice(line.lastIndexOf(' : ') + 3).split(', ');
}

async function levelPicture(browser: Browser, origin: string, name: string, options: LevelOptions) {
	const screen = options.screen ?? DEFAULT_SCREEN;
	const page = await GamePage.open(browser, origin, {
		query: `?niveau=${name}`,
		touch: options.touch,
		viewport: screen
	});
	try {
		await page.step((options.after ?? SHOWN_AFTER_FRAMES) - 1);
		const { png } = await page.picture(name);
		const { width, height } = decode(png);
		if (width !== screen.width || height !== screen.height) {
			throw new Error(`image en ${width}x${height} au lieu de ${screen.width}x${screen.height}`);
		}
		return png;
	} finally {
		await page.close();
	}
}

function numbered(png: Buffer | undefined, number: number, screen: Size) {
	const picture = png
		? decode(png)
		: { ...screen, data: Buffer.alloc(screen.width * screen.height * 4, 255) };
	paste(picture, label(String(number)), 0, 0);
	return picture;
}

export async function levelSheets(
	browser: Browser,
	origin: string,
	names: string[],
	pages: number,
	options: LevelOptions
): Promise<string[]> {
	const folder = join(options.out, 'niveaux');
	rmSync(folder, { recursive: true, force: true });
	mkdirSync(join(folder, 'images'), { recursive: true });
	const pictures: (Buffer | undefined)[] = names.map(() => undefined);
	const failures: string[] = [];
	const queue = [...names.entries()];
	const work = async () => {
		for (let next = queue.shift(); next; next = queue.shift()) {
			const [index, name] = next;
			try {
				const png = await levelPicture(browser, origin, name, options);
				writeFileSync(join(folder, 'images', `${name}.png`), png);
				pictures[index] = png;
			} catch (error) {
				failures.push(`${name} : ${error instanceof Error ? error.message : String(error)}`);
			}
		}
	};
	await Promise.all(Array.from({ length: pages }, work));
	const lines: string[] = [];
	for (let first = 0; first < names.length; first += SHEET_LEVELS) {
		const plate = String(first / SHEET_LEVELS + 1).padStart(2, '0');
		const tiles = names.slice(first, first + SHEET_LEVELS).map((name, place) => {
			const number = first + place + 1;
			lines.push(`${plate} ${number} ${name}`);
			return numbered(pictures[first + place], number, options.screen ?? DEFAULT_SCREEN);
		});
		const path = join(folder, `planche-${plate}.png`);
		writeFileSync(path, encode(sheet(tiles, SHEET_COLUMNS)));
		console.log(path);
	}
	writeFileSync(join(folder, 'noms.txt'), `${lines.join('\n')}\n`);
	return failures;
}
