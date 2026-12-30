import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { parseArgs } from 'node:util';
import {
	decode,
	differenceBetween,
	encode,
	gameErrors,
	serve,
	type Difference,
	type Picture,
	type Shot
} from './game-frames';
import { play, scenes, selectScenes, type Job } from './game-scenes';

const { values, positionals } = parseArgs({
	options: { out: { type: 'string' }, scenes: { type: 'string' } },
	allowPositionals: true
});
if (positionals.length !== 2) {
	console.error(
		'usage : bun scripts/compare-images.ts <site A> <site B> [--out dossier] [--scenes a,b]'
	);
	process.exit(2);
}

const names = selectScenes(Object.keys(scenes), values.scenes);
const servers = positionals.map((folder) => serve(folder));
const captures = servers.map(() => new Map(names.map((name) => [name, [] as Shot[]])));

const jobs: Job[] = names.flatMap((scene) =>
	servers.map(({ origin }, side) => ({
		scene,
		origin,
		label: `site ${'AB'[side]}`,
		keep: async (shot: Shot) => {
			captures[side].get(scene)!.push(shot);
		},
		count: () => {}
	}))
);

function highlight(picture: Picture, mask: Uint8Array): Picture {
	const data = Buffer.alloc(picture.data.length);
	for (let index = 0; index < mask.length; index++) {
		const at = index * 4;
		const colour = mask[index]
			? [255, 0, 0]
			: [picture.data[at] / 3, picture.data[at + 1] / 3, picture.data[at + 2] / 3];
		data.set([...colour, 255], at);
	}
	return { ...picture, data };
}

function describe({ pixels, share, highest, left, right, top, bottom }: Difference) {
	const count = String(pixels).replace(/\B(?=(\d{3})+$)/g, ' ');
	const percent = (share * 100).toFixed(3).replace('.', ',');
	return `${count} pixels différents (${percent} %), écart maximal ${highest}, zone x ${left}-${right} y ${top}-${bottom}`;
}

function compare(first: Shot, second: Shot | undefined): string | undefined {
	if (!second) return 'absente du site B';
	const a = decode(first.png);
	const b = decode(second.png);
	if (a.width !== b.width || a.height !== b.height) {
		return `tailles différentes (${a.width}x${a.height}, ${b.width}x${b.height})`;
	}
	const difference = differenceBetween(a, b);
	if (difference.pixels === 0) return undefined;
	if (values.out) {
		writeFileSync(join(values.out, `${first.name}-a.png`), first.png);
		writeFileSync(join(values.out, `${first.name}-b.png`), second.png);
		writeFileSync(
			join(values.out, `${first.name}-ecart.png`),
			encode(highlight(b, difference.mask))
		);
	}
	return describe(difference);
}

if (values.out) mkdirSync(values.out, { recursive: true });

let failures: string[];
try {
	failures = await play(jobs, 2);
} finally {
	for (const server of servers) server.stop();
}

let total = 0;
let identical = 0;
for (const scene of names) {
	const [first, second] = captures.map((side) => side.get(scene)!);
	const extra = second.filter((shot) => !first.some(({ name }) => name === shot.name));
	for (const shot of first) {
		const problem = compare(
			shot,
			second.find(({ name }) => name === shot.name)
		);
		total += 1;
		if (!problem) identical += 1;
		console.log(`${shot.name} : ${problem ?? 'identique'}`);
	}
	for (const shot of extra) {
		total += 1;
		console.log(`${shot.name} : absente du site A`);
	}
}
console.log(`${total} captures, ${identical} identiques`);

for (const message of [...failures, ...gameErrors]) console.error(message);
process.exit(identical === total && failures.length + gameErrors.length === 0 ? 0 : 1);
