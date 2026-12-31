import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import type { Browser } from 'playwright';
import type { Sides } from './button-presses';
import { buttonShots } from './button-shots';
import {
	decode,
	encode,
	gameErrors,
	GamePage,
	launch,
	serve,
	type Picture,
	type SceneState,
	type Shot,
	type Size
} from './game-frames';
import { scenes } from './game-scenes';
import { levelSheets, listedNames } from './level-shots';
import { blank, label, paste, sheet } from './shot-sheet';

const ROOT = resolve(import.meta.dirname, '../..');
const COLUMNS = 4;
const PAGES = 3;
const DEFAULT_EVERY = 12;
const DEFAULT_COUNT = 12;
const DEFAULT_CROP = { width: 640, height: 400 };
const LEAD_FRAMES = 30;
const LEVEL_PREFIX = 'niveau:';
const BUTTONS_SCENE = 'appuis';
const BUTTONS_SCREEN = { width: 844, height: 390 };
const SEARCH_FRAMES = 10;
const SEARCH_LIMIT = 6000;
const USAGE =
	'usage : cargo xtask shots [<nom>...] [niveau:<nom>...] [--niveaux] [--touch] [--out <dossier>] [--every <images>] [--from <image>] [--count <n>] [--after <images>] [--crop <largeur>x<hauteur>] [--at <x>,<y>] [--scale <n>] [--screen <largeur>x<hauteur>] [--inset <gauche>,<haut>,<droite>,<bas>] [--seed <n>] [--no-build]';

type Point = { x: number; y: number };
type Frame = { number: number; shot: Shot; focus: Point | undefined };
type Options = {
	out: string;
	every: number;
	from: number | undefined;
	count: number;
	after: number | undefined;
	crop: Size | undefined;
	at: Point | undefined;
	scale: number;
	screen: Size | undefined;
	inset: Sides;
	seed: number;
	touch: boolean;
	levels: boolean;
};

function fail(message: string): never {
	console.error(message);
	process.exit(2);
}

function whole(text: string | undefined, least: number): number | undefined {
	if (text === undefined) return undefined;
	const value = Number(text);
	if (!Number.isInteger(value) || value < least) fail(USAGE);
	return value;
}

function pair(text: string | undefined, separator: string, least: number) {
	if (text === undefined) return undefined;
	const parts = text.split(separator);
	if (parts.length !== 2) fail(USAGE);
	return parts.map((part) => whole(part, least)!) as [number, number];
}

function sides(text: string | undefined): Sides {
	const parts = text?.split(',') ?? ['0', '0', '0', '0'];
	if (parts.length !== 4) fail(USAGE);
	const [left, top, right, bottom] = parts.map((part) => whole(part, 0)!);
	return { left, top, right, bottom };
}

function readArguments() {
	const { values, positionals } = parseArgs({
		options: {
			out: { type: 'string' },
			every: { type: 'string' },
			from: { type: 'string' },
			count: { type: 'string' },
			after: { type: 'string' },
			crop: { type: 'string' },
			at: { type: 'string' },
			scale: { type: 'string' },
			screen: { type: 'string' },
			inset: { type: 'string' },
			seed: { type: 'string' },
			touch: { type: 'boolean' },
			niveaux: { type: 'boolean' }
		},
		allowPositionals: true
	});
	const crop = pair(values.crop, 'x', 1);
	const at = pair(values.at, ',', 0);
	const screen = pair(values.screen, 'x', 1);
	const from = process.env.SHOTS_FROM ?? process.cwd();
	const options: Options = {
		out: values.out ? resolve(from, values.out) : join(ROOT, 'target/captures'),
		every: whole(values.every, 1) ?? DEFAULT_EVERY,
		from: whole(values.from, 0),
		count: whole(values.count, 1) ?? DEFAULT_COUNT,
		after: whole(values.after, 1),
		crop: crop && { width: crop[0], height: crop[1] },
		at: at && { x: at[0], y: at[1] },
		scale: whole(values.scale, 1) ?? 1,
		screen: screen && { width: screen[0], height: screen[1] },
		inset: sides(values.inset),
		seed: whole(values.seed, 0) ?? 1,
		touch: values.touch ?? false,
		levels: values.niveaux ?? false
	};
	return { options, names: positionals };
}

function cut(picture: Picture, centre: Point, size: Size): Picture {
	const width = Math.min(size.width, picture.width);
	const height = Math.min(size.height, picture.height);
	const within = (value: number, most: number) => Math.round(Math.max(0, Math.min(value, most)));
	const left = within(centre.x - width / 2, picture.width - width);
	const top = within(centre.y - height / 2, picture.height - height);
	const out = blank(width, height);
	for (let y = 0; y < height; y++) {
		const from = ((top + y) * picture.width + left) * 4;
		picture.data.copy(out.data, y * width * 4, from, from + width * 4);
	}
	return out;
}

function enlarge(picture: Picture, scale: number): Picture {
	if (scale === 1) return picture;
	const out = blank(picture.width * scale, picture.height * scale);
	for (let y = 0; y < out.height; y++) {
		for (let x = 0; x < out.width; x++) {
			const from = (Math.floor(y / scale) * picture.width + Math.floor(x / scale)) * 4;
			picture.data.copy(out.data, (y * out.width + x) * 4, from, from + 4);
		}
	}
	return out;
}

function tile(frame: Frame, options: Options): Picture {
	const whole = decode(frame.shot.png);
	const centre = options.at ?? frame.focus ?? { x: whole.width / 2, y: whole.height / 2 };
	const size = options.crop ?? (frame.focus || options.at ? DEFAULT_CROP : whole);
	const picture = enlarge(cut(whole, centre, size), options.scale);
	paste(picture, label(String(frame.number)), 0, 0);
	return picture;
}

function publish(name: string, frames: Frame[], options: Options) {
	if (frames.length === 0) throw new Error('aucune image');
	const folder = join(options.out, name);
	rmSync(folder, { recursive: true, force: true });
	mkdirSync(join(folder, 'images'), { recursive: true });
	for (const frame of frames) {
		writeFileSync(join(folder, 'images', `${frame.number}.png`), frame.shot.png);
	}
	const path = join(folder, 'planche.png');
	writeFileSync(
		path,
		encode(
			sheet(
				frames.map((frame) => tile(frame, options)),
				COLUMNS
			)
		)
	);
	console.log(path);
}

async function reach(
	page: GamePage,
	done: (scene: SceneState) => boolean,
	pace: (scene: SceneState) => number
): Promise<SceneState> {
	for (let stepped = 0; stepped < SEARCH_LIMIT; ) {
		const scene = await page.scene();
		if (scene && done(scene)) return scene;
		const frames = scene ? Math.max(1, pace(scene)) : SEARCH_FRAMES;
		await page.step(frames);
		stepped += frames;
	}
	throw new Error('la scène ne répond pas');
}

async function exhibitFrames(browser: Browser, origin: string, name: string, options: Options) {
	const address = { query: `?vitrine=${name}&graine=${options.seed}`, touch: options.touch };
	const open = async () => {
		const page = await GamePage.open(browser, origin, address);
		if (options.screen) await page.resize(options.screen);
		return page;
	};
	let from = options.from;
	if (from === undefined) {
		const scout = await open();
		const scene = await reach(
			scout,
			(seen) => seen.start !== null || seen.done,
			() => SEARCH_FRAMES
		);
		await scout.close();
		if (scene.start === null) throw new Error("l'action n'a jamais commencé");
		from = Math.max(0, scene.start - LEAD_FRAMES);
	}
	const page = await open();
	const first = from;
	await reach(
		page,
		(seen) => seen.frame >= first,
		(seen) => first - seen.frame
	);
	const frames: Frame[] = [];
	for (let index = 0; index < options.count; index++) {
		if (index > 0) await page.step(options.every - 1);
		const shot = await page.picture(name);
		const scene = await page.scene();
		if (!scene) throw new Error('la scène ne répond pas');
		frames.push({ number: scene.frame, shot, focus: { x: scene.x, y: scene.y } });
	}
	await page.close();
	return frames;
}

async function screenFrames(browser: Browser, origin: string, name: string, options: Options) {
	const pages: GamePage[] = [];
	const frames: Frame[] = [];
	try {
		await scenes[name]({
			open: async (wanted) => {
				const page = await GamePage.open(browser, origin, {
					...wanted,
					capture: options.screen
				});
				pages.push(page);
				return page;
			},
			keep: async (shot) => {
				frames.push({ number: frames.length + 1, shot, focus: undefined });
			},
			count: () => {}
		});
	} finally {
		await Promise.all(pages.map((page) => page.close()));
	}
	return frames;
}

async function films(browser: Browser, origin: string, names: string[], options: Options) {
	const exhibits = await listedNames(browser, origin, 'vitrine');
	const queue = names.length > 0 ? [...names] : [...exhibits];
	const unknown = queue.filter((name) => !exhibits.includes(name) && !(name in scenes) && name !== BUTTONS_SCENE);
	if (unknown.length > 0) {
		const known = [...exhibits, ...Object.keys(scenes), BUTTONS_SCENE].join(', ');
		throw new Error(`nom inconnu : ${unknown.join(', ')}\nnoms : ${known}\n${USAGE}`);
	}
	const failures: string[] = [];
	const work = async () => {
		for (let name = queue.shift(); name; name = queue.shift()) {
			try {
				if (name === BUTTONS_SCENE) {
					const screen = { size: options.screen ?? BUTTONS_SCREEN, inset: options.inset };
					failures.push(...(await buttonShots(browser, origin, options.out, screen)));
					continue;
				}
				const film = exhibits.includes(name) ? exhibitFrames : screenFrames;
				publish(name, await film(browser, origin, name, options), options);
			} catch (error) {
				failures.push(`${name} : ${error instanceof Error ? error.message : String(error)}`);
			}
		}
	};
	await Promise.all(Array.from({ length: PAGES }, work));
	return failures;
}

async function levels(browser: Browser, origin: string, names: string[], options: Options) {
	const known = await listedNames(browser, origin, 'niveau');
	const wanted = options.levels ? known : names;
	const unknown = wanted.filter((name) => !known.includes(name));
	if (unknown.length > 0) {
		throw new Error(`niveau inconnu : ${unknown.join(', ')}\nnoms : ${known.join(', ')}\n${USAGE}`);
	}
	return levelSheets(browser, origin, wanted, PAGES, options);
}

async function main() {
	const { options, names } = readArguments();
	const levelNames = names
		.filter((name) => name.startsWith(LEVEL_PREFIX))
		.map((name) => name.slice(LEVEL_PREFIX.length));
	const others = names.filter((name) => !name.startsWith(LEVEL_PREFIX));
	const wantsLevels = options.levels || levelNames.length > 0;
	const server = serve(join(ROOT, 'web/build'));
	const failures: string[] = [];
	try {
		const browser = await launch();
		try {
			if (wantsLevels) {
				failures.push(...(await levels(browser, server.origin, levelNames, options)));
			}
			if (!wantsLevels || others.length > 0) {
				failures.push(...(await films(browser, server.origin, others, options)));
			}
		} finally {
			await browser.close();
		}
	} finally {
		server.stop();
	}
	for (const failure of [...failures, ...gameErrors]) console.error(failure);
	if (failures.length > 0 || gameErrors.length > 0) process.exit(1);
}

await main();
