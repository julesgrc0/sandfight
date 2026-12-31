import { existsSync, readdirSync, readFileSync, renameSync, rmSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';

const siteDir = resolve(import.meta.dirname, '..');
const generatedDir = join(siteDir, 'static', 'game');
const hiddenDir = join(siteDir, '.game-hidden');
const generatedPrefix = 'game/';

function sourceFiles(dir: string): string[] {
	return readdirSync(dir).flatMap((name) => {
		const path = join(dir, name);
		if (statSync(path).isDirectory()) return sourceFiles(path);
		return /\.(svelte|ts|js)$/.test(name) ? [path] : [];
	});
}

function generatedAssetImports(): string[] {
	const pattern = /\basset\(\s*['"`]\/?game\//;
	return sourceFiles(join(siteDir, 'src')).filter((path) =>
		pattern.test(readFileSync(path, 'utf8'))
	);
}

function recoverFromInterruptedRun() {
	if (!existsSync(hiddenDir)) return;
	if (existsSync(generatedDir)) rmSync(hiddenDir, { recursive: true });
	else renameSync(hiddenDir, generatedDir);
}

recoverFromInterruptedRun();

const hidden = existsSync(generatedDir);
let restored = !hidden;

function restore() {
	if (restored) return;
	restored = true;
	if (existsSync(hiddenDir) && !existsSync(generatedDir)) renameSync(hiddenDir, generatedDir);
}

for (const signal of ['SIGINT', 'SIGTERM'] as const) {
	process.on(signal, () => {
		restore();
		process.exit(1);
	});
}

let exitCode = 1;
try {
	if (hidden) renameSync(generatedDir, hiddenDir);

	const sync = Bun.spawnSync(['bunx', 'svelte-kit', 'sync'], {
		cwd: siteDir,
		stdout: 'inherit',
		stderr: 'inherit'
	});
	if (sync.exitCode === 0) {
		const check = Bun.spawnSync(['bunx', 'svelte-check', '--tsconfig', './tsconfig.json'], {
			cwd: siteDir,
			stdout: 'inherit',
			stderr: 'inherit'
		});
		exitCode = check.exitCode ?? 1;
	} else {
		exitCode = sync.exitCode ?? 1;
	}

	const offenders = generatedAssetImports();
	if (offenders.length > 0) {
		console.error(
			`asset() ne doit pas recevoir de fichier de ${generatedPrefix} (absent en CI) : ${offenders.join(', ')}`
		);
		exitCode = 1;
	}
} finally {
	restore();
}

process.exit(exitCode);
