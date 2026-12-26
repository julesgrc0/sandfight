import { parseArgs } from 'node:util';
import { gameErrors, type FrameCounts } from './game-frames';
import { play, selectScenes, type Job } from './game-scenes';

const origin = process.env.E2E_URL ?? 'http://localhost:4173';

const MENU = { least: 2, mean: 5, max: 5 };
const MATCH = { least: 4, mean: 10, max: 15 };
const LIMITS: Record<string, { least: number; mean: number; max: number }> = {
	menus: MENU,
	reglages: MENU,
	partie: MATCH,
	tour: MATCH,
	temps: { ...MATCH, least: 6 },
	tutoriel: MENU,
	lecon: { ...MATCH, least: 3 },
	tactile: MATCH
};

const { values } = parseArgs({ options: { scenes: { type: 'string' } } });
const names = selectScenes(Object.keys(LIMITS), values.scenes);
const measured = new Map(names.map((name) => [name, [] as FrameCounts[]]));

const jobs: Job[] = names.map((scene) => ({
	scene,
	origin,
	label: scene,
	keep: async () => {},
	count: (frames) => {
		measured.get(scene)!.push(...frames);
	}
}));

function summary(numbers: number[]) {
	const ordered = [...numbers].sort((a, b) => a - b);
	return {
		mean: ordered.reduce((sum, value) => sum + value, 0) / Math.max(ordered.length, 1),
		p95: ordered[Math.max(0, Math.ceil(0.95 * ordered.length) - 1)] ?? 0,
		max: ordered.at(-1) ?? 0
	};
}

function row(cells: (string | number)[]) {
	const widths = [9, 7, 9, 5, 5, 13, 5, 12];
	return cells
		.map((cell, column) =>
			column === 0 ? String(cell).padEnd(widths[column]) : String(cell).padStart(widths[column])
		)
		.join('  ');
}

const failures = await play(jobs, 2);

console.log(
	row(['scène', 'images', 'appels', 'p95', 'max', 'textures moy.', 'max', 'programmes']) +
		'  verdict'
);
let over = 0;
for (const name of names) {
	const frames = measured.get(name)!;
	const draws = summary(frames.map((frame) => frame.draws));
	const textures = summary(frames.map((frame) => frame.textures));
	const programs = summary(frames.map((frame) => frame.programs));
	const limit = LIMITS[name];
	const holds =
		frames.length > 0 &&
		draws.mean >= limit.least &&
		draws.mean <= limit.mean &&
		draws.max <= limit.max;
	if (!holds) over += 1;
	console.log(
		row([
			name,
			frames.length,
			draws.mean.toFixed(1),
			draws.p95,
			draws.max,
			textures.mean.toFixed(1),
			textures.max,
			programs.max
		]) + `  ${holds ? 'tient' : 'hors limites'}`
	);
}
console.log(
	over === 0
		? 'appels de dessin : tout tient'
		: `appels de dessin : ${over} scènes hors limites`
);

for (const message of [...failures, ...gameErrors]) console.error(message);
process.exit(over === 0 && failures.length + gameErrors.length === 0 ? 0 : 1);
