import type { Plugin } from 'vite';
import { loadEnv } from 'vite';
import { defineConfig } from 'vitest/config';
import tailwindcss from '@tailwindcss/vite';
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { releasePlugin } from './release-plugin.ts';
import { LANGS, PAGE_PATHS, SOURCE_LANG, localizedPath } from './src/lib/i18n/lang.ts';

const base = (process.env.BASE_PATH ?? '') as '' | `/${string}`;

const translatedPages = LANGS.filter((lang) => lang !== SOURCE_LANG).flatMap((lang) =>
	PAGE_PATHS.map((page) => localizedPath(page, lang) as `/${string}`)
);

const reloadGame: Plugin = {
	name: 'reload-game',
	configureServer(server) {
		let pending: ReturnType<typeof setTimeout> | undefined;
		const reload = (file: string) => {
			if (!file.replaceAll('\\', '/').endsWith('static/game/sandfight.js')) return;
			clearTimeout(pending);
			pending = setTimeout(() => server.ws.send({ type: 'full-reload' }), 100);
		};
		server.watcher.on('add', reload);
		server.watcher.on('change', reload);
	}
};

export default defineConfig(({ mode }) => {
	const env = loadEnv(mode, process.cwd(), '');
	const repo = env.PUBLIC_GITHUB_REPO || 'julesgrc0/sandfight';
	return {
		plugins: [
			reloadGame,
			releasePlugin(repo, env.GITHUB_TOKEN || undefined),
			tailwindcss(),
			sveltekit({
				compilerOptions: {
					runes: ({ filename }) =>
						filename.split(/[/\\]/).includes('node_modules') ? undefined : true
				},
				adapter: adapter(),
				paths: { base },
				prerender: { entries: ['*', ...translatedPages] },
				inlineStyleThreshold: 80000
			})
		],
		test: {
			expect: { requireAssertions: true },
			include: ['src/**/*.{test,spec}.{js,ts}'],
			environment: 'node'
		}
	};
});
