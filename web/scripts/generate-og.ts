import { join, resolve } from 'node:path';

const url = process.argv[2];
const chrome = process.env.CHROME_PATH;
if (!url || !chrome) {
	console.error('usage: CHROME_PATH=<chrome> bun scripts/generate-og.ts <url>');
	process.exit(1);
}

const output = join(resolve(import.meta.dirname, '..'), 'static', 'og.png');
const run = Bun.spawnSync(
	[
		chrome,
		'--headless=new',
		'--no-sandbox',
		'--hide-scrollbars',
		'--force-device-scale-factor=1',
		'--window-size=1200,630',
		'--virtual-time-budget=4000',
		`--screenshot=${output}`,
		url
	],
	{ stdout: 'inherit', stderr: 'inherit' }
);
process.exit(run.exitCode ?? 1);
