import { describe, expect, it, vi } from 'vitest';
import { trackAudioContexts } from './audio';

class FakeContext {
	state = 'running';
	close = vi.fn(async () => {
		this.state = 'closed';
	});
}

describe('trackAudioContexts', () => {
	it('closes every context created while tracking', () => {
		const host = { AudioContext: FakeContext as unknown as new () => AudioContext };
		const tracker = trackAudioContexts(host);
		const first = new host.AudioContext();
		const second = new host.AudioContext();
		tracker.silence();
		expect((first as unknown as FakeContext).close).toHaveBeenCalledOnce();
		expect((second as unknown as FakeContext).close).toHaveBeenCalledOnce();
	});

	it('restores the original constructor', () => {
		const original = FakeContext as unknown as new () => AudioContext;
		const host = { AudioContext: original };
		const tracker = trackAudioContexts(host);
		expect(host.AudioContext).not.toBe(original);
		tracker.restore();
		expect(host.AudioContext).toBe(original);
	});

	it('does nothing without Web Audio', () => {
		const host = {};
		const tracker = trackAudioContexts(host);
		tracker.silence();
		tracker.restore();
		expect(host).toEqual({});
	});
});
