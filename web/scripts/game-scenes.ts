import {
	decode,
	differenceBetween,
	GamePage,
	launch,
	type FrameCounts,
	type OpenOptions,
	type Shot
} from './game-frames';

export type SceneRun = {
	open(options: OpenOptions): Promise<GamePage>;
	keep(shot: Shot): Promise<void>;
	count(frames: FrameCounts[]): void;
};

export type Job = {
	scene: string;
	origin: string;
	label: string;
	keep: SceneRun['keep'];
	count: SceneRun['count'];
};

type Point = { x: number; y: number };

const PLAY_BUTTON = { x: 639, y: 343 };
const SETTINGS_BUTTON = { x: 639, y: 393 };
const LOCAL_BUTTON = { x: 640, y: 318 };
const LAUNCH_BUTTON = { x: 1184, y: 34 };
const TUTORIAL_BUTTON = { x: 640, y: 418 };
const ELEMENTS_SECTION = { x: 1195, y: 82 };
const TOOLS_SECTION = { x: 720, y: 82 };
const CLOSED_LEVEL = { x: 1190, y: 280 };
const ROCKET_MISSION = { x: 380, y: 280 };
const EARTH_LESSON = { x: 937, y: 356 };
const PAGE_NOTCHES = 3;
const NOTCH = 120;
const SCROLL_FRAMES = 20;
const SETTINGS_TABS: [string, Point][] = [
	['general', { x: 307, y: 94 }],
	['clavier', { x: 739, y: 94 }],
	['graphismes', { x: 538, y: 94 }],
	['manette', { x: 940, y: 94 }]
];
const TIME_WEAPON = { x: 849, y: 456 };
const ZOOM_POINT = { x: 640, y: 300 };
const PHONE_PLAY_BUTTON = { x: 422, y: 163 };
const PHONE_LOCAL_BUTTON = { x: 420, y: 131 };
const PHONE_LAUNCH_BUTTON = { x: 748, y: 30 };

const DRAWN_BUTTON = { x: 877, y: 98 };
const DRAWING_ROW = { x: 1060, y: 628 };
const SHAPED_CHOICE = { x: 1060, y: 570 };
const READY_BUTTON = { x: 639, y: 393 };
const SHAPE_DONE_BUTTON = { x: 174, y: 202 };
const SHAPE_LINE: Point[] = [
	{ x: 500, y: 300 },
	{ x: 580, y: 200 },
	{ x: 660, y: 390 },
	{ x: 760, y: 190 },
	{ x: 860, y: 330 },
	{ x: 960, y: 210 },
	{ x: 1060, y: 360 },
	{ x: 1134, y: 280 }
];
const PHONE_DRAWN_BUTTON = { x: 294, y: 142 };
const PHONE_DRAWING_ROW = { x: 607, y: 194 };
const PHONE_SHAPED_CHOICE = { x: 619, y: 310 };
const PHONE_READY_BUTTON = { x: 421, y: 227 };
const PHONE_SHAPE_DONE_BUTTON = { x: 166, y: 268 };
const PHONE_SHAPE_LINE: Point[] = [
	{ x: 440, y: 200 },
	{ x: 490, y: 130 },
	{ x: 540, y: 210 },
	{ x: 600, y: 110 },
	{ x: 650, y: 190 },
	{ x: 700, y: 140 },
	{ x: 756, y: 200 }
];

const SHOT_FRAMES = 1;
const HOME_FRAMES = 150;
const LOBBY_FRAMES = 30;
const EXERCISE_FRAMES = 120;
const MATCH_START_FRAMES = 1010;
const SCREEN_SHARE = 0.05;
const MATCH_SHARE = 0.5;
const THEMES = [
	'printemps',
	'ete',
	'automne',
	'hiver',
	'noel',
	'halloween',
	'paques',
	'nouvelan'
];

const ULTRA = {
	graphics: {
		preset: 'Ultra',
		fps_limit: 'Unlimited',
		vsync: true,
		interpolation: true,
		animations: true,
		screen_shake: true,
		particles: 'Many',
		explosion_light: true,
		animated_fog: true,
		terrain_rate: 'EveryFrame',
		show_stats: false
	}
};

function expectNewScreen(scene: string, before: Shot, after: Shot, least = SCREEN_SHARE) {
	if (differenceBetween(decode(before.png), decode(after.png)).share <= least) {
		throw new Error(`la scène ${scene} n'a pas changé d'écran`);
	}
}

async function homeShot(run: SceneRun, theme: string, frames: number) {
	const page = await run.open({ query: `?theme=${theme}` });
	await page.step(frames);
	const shot = await page.shot('accueil');
	await page.close();
	return shot;
}

const click = (page: GamePage, point: Point) => page.click(point.x, point.y);
const touch = (page: GamePage, point: Point) => page.touch(point.x, point.y);

async function follow(scene: string, page: GamePage, press: typeof click, path: [string, Point][]) {
	let before = await page.shot('avant-clic');
	for (const [name, point] of path) {
		await press(page, point);
		const after = await page.shot('apres-clic');
		expectNewScreen(`${scene}, clic "${name}" (${point.x}, ${point.y}),`, before, after);
		before = after;
	}
}

async function openLocalMatch(run: SceneRun, query: string) {
	const page = await run.open({ query, settings: ULTRA });
	await page.step(LOBBY_FRAMES - SHOT_FRAMES);
	await click(page, PLAY_BUTTON);
	await click(page, LOCAL_BUTTON);
	const lobby = await page.shot('salon');
	await click(page, LAUNCH_BUTTON);
	return { page, lobby };
}

export const scenes: Record<string, (run: SceneRun) => Promise<void>> = {
	async menus(run) {
		const page = await run.open({ query: '?theme=ete' });
		await page.step(HOME_FRAMES);
		const home = await page.shot('accueil');
		await run.keep(home);
		run.count(await page.step(60));
		await click(page, PLAY_BUTTON);
		const play = await page.shot('jouer');
		expectNewScreen('menus', home, play);
		await run.keep(play);
		run.count(await page.step(60));
		await click(page, LOCAL_BUTTON);
		const local = await page.shot('locale');
		expectNewScreen('menus', play, local);
		await run.keep(local);
		run.count(await page.step(60));
	},
	async reglages(run) {
		const page = await run.open({ query: '?theme=automne' });
		await page.step(HOME_FRAMES - SHOT_FRAMES);
		let previous = await page.shot('accueil');
		await click(page, SETTINGS_BUTTON);
		for (const [name, tab] of SETTINGS_TABS) {
			await click(page, tab);
			const shot = await page.shot(`reglages-${name}`);
			expectNewScreen('reglages', previous, shot);
			await run.keep(shot);
			run.count(await page.step(30));
			previous = shot;
		}
	},
	async saisons(run) {
		let previous: Shot | undefined;
		for (const theme of THEMES) {
			const page = await run.open({ query: `?theme=${theme}` });
			await page.step(HOME_FRAMES);
			const shot = await page.shot(`accueil-${theme}`);
			if (previous) expectNewScreen('saisons', previous, shot);
			await run.keep(shot);
			previous = shot;
			await page.close();
		}
	},
	async partie(run) {
		const home = await homeShot(run, 'printemps', 119);
		const page = await run.open({ query: '?stress&theme=printemps' });
		for (const [name, frames] of [
			['120', 119],
			['600', 479],
			['1200', 599]
		] as const) {
			run.count(await page.step(frames));
			const shot = await page.shot(`partie-${name}`);
			if (name === '120') expectNewScreen('partie', home, shot, MATCH_SHARE);
			await run.keep(shot);
		}
	},
	async zooms(run) {
		const home = await homeShot(run, 'hiver', 330);
		const page = await run.open({ query: '?stress&theme=hiver' });
		await page.step(300);
		await page.hover(ZOOM_POINT.x, ZOOM_POINT.y);
		for (let level = 1; level <= 6; level++) {
			await page.wheel(level === 1 ? 600 : -120);
			await page.step(30);
			const shot = await page.shot(`zoom-${level}`);
			if (level === 1) expectNewScreen('zooms', home, shot, MATCH_SHARE);
			await run.keep(shot);
		}
	},
	async tour(run) {
		const { page, lobby } = await openLocalMatch(run, '?theme=printemps');
		run.count(await page.step(MATCH_START_FRAMES));
		const start = await page.shot('tour-debut');
		expectNewScreen('tour', lobby, start, MATCH_SHARE);
		await run.keep(start);
		await page.down('ArrowUp');
		await page.step(40);
		await page.up('ArrowUp');
		await page.step(5);
		await run.keep(await page.shot('tour-visee'));
		await page.key('Tab');
		await page.step(30);
		await run.keep(await page.shot('tour-arsenal'));
		await page.key('Tab');
		await page.key('t');
		await page.step(30);
		await run.keep(await page.shot('tour-discussion'));
		await page.key('t');
		await page.down('Space');
		await page.step(35);
		await run.keep(await page.shot('tour-puissance'));
		await page.up('Space');
		for (const [index, wait] of [15, 20, 20, 20, 20, 20, 30, 40].entries()) {
			run.count(await page.step(wait));
			await run.keep(await page.shot(`tour-tir-${wait}-${index + 1}`));
		}
	},
	async temps(run) {
		const { page, lobby } = await openLocalMatch(run, '?theme=halloween');
		await page.step(MATCH_START_FRAMES);
		await page.key('Tab');
		await page.step(20);
		await click(page, TIME_WEAPON);
		await page.key('Space');
		for (let turn = 1; turn <= 8; turn++) {
			if (turn === 2 || turn === 5) {
				await page.down('Space');
				await page.step(25);
				await page.up('Space');
			}
			run.count(await page.step(110));
			const shot = await page.shot(`temps-${turn}`);
			if (turn === 1) expectNewScreen('temps', lobby, shot, MATCH_SHARE);
			await run.keep(shot);
		}
	},
	async tutoriel(run) {
		const page = await run.open({ query: '?theme=ete' });
		await page.step(HOME_FRAMES);
		await click(page, PLAY_BUTTON);
		const play = await page.shot('jouer');
		await click(page, TUTORIAL_BUTTON);
		const top = await page.shot('tutoriel-haut');
		expectNewScreen('tutoriel', play, top);
		await run.keep(top);
		run.count(await page.step(60));
		await page.hover(ZOOM_POINT.x, ZOOM_POINT.y);
		for (let notch = 0; notch < PAGE_NOTCHES; notch++) {
			await page.wheel(NOTCH);
			await page.step(SCROLL_FRAMES);
		}
		const middle = await page.shot('tutoriel-milieu');
		expectNewScreen('tutoriel', top, middle);
		await run.keep(middle);
		await click(page, ELEMENTS_SECTION);
		const elements = await page.shot('tutoriel-bas');
		expectNewScreen('tutoriel', middle, elements);
		await run.keep(elements);
		run.count(await page.step(60));
		await follow('tutoriel', page, click, [
			['onglet Outils', TOOLS_SECTION],
			['niveau fermé', CLOSED_LEVEL]
		]);
		await run.keep(await page.shot('tutoriel-ferme'));
	},
	async lecon(run) {
		const tutorial: [string, Point][] = [
			['Jouer', PLAY_BUTTON],
			['Tutoriel', TUTORIAL_BUTTON]
		];
		const exercises: [string, [string, Point][]][] = [
			['mission', [...tutorial, ['Roquette Facile', ROCKET_MISSION]]],
			[
				'lecon',
				[...tutorial, ['onglet Bac à sable', ELEMENTS_SECTION], ['leçon Terre', EARTH_LESSON]]
			]
		];
		for (const [name, path] of exercises) {
			const page = await run.open({ query: '?theme=ete' });
			await page.step(HOME_FRAMES);
			const home = await page.shot('accueil');
			await follow('lecon', page, click, path);
			run.count(await page.step(EXERCISE_FRAMES));
			const shot = await page.shot(`lecon-${name}`);
			expectNewScreen('lecon', home, shot, MATCH_SHARE);
			await run.keep(shot);
			await page.close();
		}
	},
	async forme(run) {
		const page = await run.open({ query: '?theme=ete' });
		await page.step(HOME_FRAMES);
		await follow('forme', page, click, [
			['Jouer', PLAY_BUTTON],
			['Locale', LOCAL_BUTTON],
			['Dessinée', DRAWN_BUTTON],
			['Dessin', DRAWING_ROW],
			['Forme de la carte', SHAPED_CHOICE]
		]);
		const settings = await page.shot('forme-reglages');
		await run.keep(settings);
		await follow('forme', page, click, [
			['Lancer', LAUNCH_BUTTON],
			['Prêt', READY_BUTTON]
		]);
		await page.drag(SHAPE_LINE);
		const trace = await page.shot('forme-trace');
		expectNewScreen('forme', settings, trace, MATCH_SHARE);
		await run.keep(trace);
		await click(page, SHAPE_DONE_BUTTON);
		run.count(await page.step(MATCH_START_FRAMES));
		const map = await page.shot('forme-carte');
		expectNewScreen('forme', trace, map, MATCH_SHARE);
		await run.keep(map);
	},
	async formeTactile(run) {
		const page = await run.open({ query: '?theme=ete', touch: true });
		await page.step(HOME_FRAMES);
		await follow('forme tactile', page, touch, [
			['Jouer', PHONE_PLAY_BUTTON],
			['Locale', PHONE_LOCAL_BUTTON],
			['Dessinée', PHONE_DRAWN_BUTTON],
			['Dessin', PHONE_DRAWING_ROW],
			['Forme de la carte', PHONE_SHAPED_CHOICE]
		]);
		const settings = await page.shot('forme-tactile-reglages');
		await run.keep(settings);
		await follow('forme tactile', page, touch, [
			['Lancer', PHONE_LAUNCH_BUTTON],
			['Prêt', PHONE_READY_BUTTON]
		]);
		await page.swipe(PHONE_SHAPE_LINE);
		const trace = await page.shot('forme-tactile-trace');
		expectNewScreen('forme tactile', settings, trace, MATCH_SHARE);
		await run.keep(trace);
		await touch(page, PHONE_SHAPE_DONE_BUTTON);
		run.count(await page.step(MATCH_START_FRAMES));
		const map = await page.shot('forme-tactile-carte');
		expectNewScreen('forme tactile', trace, map, MATCH_SHARE);
		await run.keep(map);
	},
	async tactile(run) {
		const page = await run.open({ query: '?theme=ete', touch: true, settings: ULTRA });
		await page.step(60);
		const home = await page.shot('tactile-accueil');
		await run.keep(home);
		await touch(page, PHONE_PLAY_BUTTON);
		const play = await page.shot('tactile-jouer');
		expectNewScreen('tactile', home, play);
		await run.keep(play);
		await touch(page, PHONE_LOCAL_BUTTON);
		const local = await page.shot('tactile-locale');
		expectNewScreen('tactile', play, local);
		await run.keep(local);
		await touch(page, PHONE_LAUNCH_BUTTON);
		run.count(await page.step(MATCH_START_FRAMES));
		const start = await page.shot('tactile-tour');
		expectNewScreen('tactile', local, start, MATCH_SHARE);
		await run.keep(start);
		await page.down('ArrowUp');
		await page.step(40);
		await page.up('ArrowUp');
		run.count(await page.step(30));
		await run.keep(await page.shot('tactile-visee'));
	}
};

export function selectScenes(available: string[], wanted: string | undefined): string[] {
	if (wanted === undefined) return available;
	const names = wanted.split(',');
	const unknown = names.filter((name) => !available.includes(name));
	if (unknown.length > 0) throw new Error(`scène inconnue : ${unknown.join(', ')}`);
	return available.filter((name) => names.includes(name));
}

export async function play(jobs: Job[], browsers: number): Promise<string[]> {
	const queue = [...jobs];
	const failures: string[] = [];
	const work = async () => {
		const browser = await launch();
		try {
			for (let job = queue.shift(); job; job = queue.shift()) {
				const { scene, origin, label, keep, count } = job;
				const pages: GamePage[] = [];
				const open = async (options: OpenOptions) => {
					const page = await GamePage.open(browser, origin, options);
					pages.push(page);
					return page;
				};
				try {
					await scenes[scene]({ open, keep, count });
				} catch (error) {
					failures.push(`${label} : ${error instanceof Error ? error.message : String(error)}`);
				} finally {
					await Promise.all(pages.map((page) => page.close()));
				}
			}
		} finally {
			await browser.close();
		}
	};
	await Promise.all(Array.from({ length: browsers }, work));
	return failures;
}
