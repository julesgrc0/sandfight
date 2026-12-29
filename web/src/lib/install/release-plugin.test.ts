import { describe, expect, it, vi } from 'vitest';
import type { Plugin, ResolvedConfig } from 'vite';
import { releasePlugin } from '../../../release-plugin.ts';

type Hooks = {
	configResolved: (config: ResolvedConfig) => void;
	resolveId: (id: string) => string | undefined;
	load: (id: string) => Promise<string | undefined>;
};

const hooksOf = (plugin: Plugin) => plugin as unknown as Hooks;

const release = {
	tag_name: 'v9.9.9',
	published_at: '2026-12-15T10:00:00Z',
	assets: []
};

describe('releasePlugin', () => {
	it('resolves the virtual module only', () => {
		const hooks = hooksOf(releasePlugin('x/y', undefined));
		expect(hooks.resolveId('virtual:release')).toBe('\0virtual:release');
		expect(hooks.resolveId('other')).toBeUndefined();
	});

	it('does not call the network outside a build', async () => {
		const fetcher = vi.fn(async () => Response.json(release));
		const hooks = hooksOf(releasePlugin('x/y', 'secret', fetcher as unknown as typeof fetch));
		hooks.configResolved({ command: 'serve' } as ResolvedConfig);
		const code = await hooks.load('\0virtual:release');
		expect(fetcher).not.toHaveBeenCalled();
		expect(code).toContain('export const downloads =');
		expect(code).not.toContain('v9.9.9');
	});

	it('fetches the release once for several loads', async () => {
		const fetcher = vi.fn(async () => Response.json(release));
		const hooks = hooksOf(releasePlugin('x/y', undefined, fetcher as unknown as typeof fetch));
		hooks.configResolved({ command: 'build' } as ResolvedConfig);
		const [first, second] = await Promise.all([
			hooks.load('\0virtual:release'),
			hooks.load('\0virtual:release')
		]);
		expect(fetcher).toHaveBeenCalledTimes(1);
		expect(first).toBe(second);
	});

	it('bakes the release into the module without the token', async () => {
		const fetcher = vi.fn(async () => Response.json(release));
		const hooks = hooksOf(releasePlugin('x/y', 'secret-token', fetcher as unknown as typeof fetch));
		hooks.configResolved({ command: 'build' } as ResolvedConfig);
		const code = await hooks.load('\0virtual:release');
		expect(fetcher).toHaveBeenCalledTimes(1);
		expect(code).toContain('v9.9.9');
		expect(code).not.toContain('secret-token');
	});
});
