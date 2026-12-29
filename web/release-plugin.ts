import type { Plugin } from 'vite';
import { fetchDownloads, toDownloads } from './src/lib/install/downloads.ts';

const moduleId = 'virtual:release';
const resolvedId = '\0' + moduleId;

export const releasePlugin = (
	repo: string,
	token: string | undefined,
	fetcher: typeof fetch = fetch
): Plugin => {
	let building = false;
	let module: Promise<string> | undefined;
	const render = async () => {
		const downloads = building
			? await fetchDownloads(repo, token, fetcher)
			: toDownloads(repo, null);
		return `export const downloads = ${JSON.stringify(downloads)};`;
	};
	return {
		name: 'release',
		configResolved(config) {
			building = config.command === 'build';
		},
		resolveId(id) {
			return id === moduleId ? resolvedId : undefined;
		},
		load(id) {
			if (id !== resolvedId) return undefined;
			module ??= render();
			return module;
		}
	};
};
