import type { Plugin } from 'vite';
import { defineConfig } from 'vitest/config';
import tailwindcss from '@tailwindcss/vite';
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { releasePlugin } from './release-plugin.ts';

const base = (process.env.BASE_PATH ?? '') as '' | `/${string}`;
const repo = process.env.PUBLIC_GITHUB_REPO || 'julesgrc0/sandfight';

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

export default defineConfig({
	plugins: [
		reloadGame,
		releasePlugin(repo, process.env.GITHUB_TOKEN),
		tailwindcss(),
		sveltekit({
			compilerOptions: {
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},
			adapter: adapter(),
			paths: { base },
			inlineStyleThreshold: 80000
		})
	],
	test: {
		expect: { requireAssertions: true },
		include: ['src/**/*.{test,spec}.{js,ts}'],
		environment: 'node'
	}
});
