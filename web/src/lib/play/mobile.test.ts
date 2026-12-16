import { describe, expect, it, vi } from 'vitest';
import { GAME_VIEWPORT, enterFullscreen, lockViewport } from './mobile';

describe('lockViewport', () => {
	it('forbids zooming and restores the previous content', () => {
		const meta = { content: 'width=device-width, initial-scale=1' };
		const restore = lockViewport(meta);
		expect(meta.content).toBe(GAME_VIEWPORT);
		expect(meta.content).toContain('user-scalable=no');
		expect(meta.content).toContain('maximum-scale=1');
		restore();
		expect(meta.content).toBe('width=device-width, initial-scale=1');
	});
});

describe('enterFullscreen', () => {
	it('requests fullscreen when the API exists', () => {
		const requestFullscreen = vi.fn(() => Promise.resolve());
		expect(enterFullscreen({ requestFullscreen })).toBe(true);
		expect(requestFullscreen).toHaveBeenCalledOnce();
	});

	it('does nothing when the API is missing', () => {
		expect(enterFullscreen({})).toBe(false);
	});

	it('ignores a refused request', async () => {
		const requestFullscreen = vi.fn(() => Promise.reject(new Error('refused')));
		expect(enterFullscreen({ requestFullscreen })).toBe(true);
		await Promise.resolve();
		expect(requestFullscreen).toHaveBeenCalledOnce();
	});
});
