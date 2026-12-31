import { describe, expect, it, vi } from 'vitest';
import { trackAudioContexts } from './audio';

class FakeContext {
	state = 'running';
	resume = vi.fn(async () => {});
	close = vi.fn(async () => {
		this.state = 'closed';
	});
}

describe('trackAudioContexts', () => {
	it('closes every context created while tracking', () => {
		const host = {
			AudioContext: FakeContext as unknown as new () => AudioContext
		};
		const tracker = trackAudioContexts(host, new EventTarget());
		const first = new host.AudioContext();
		const second = new host.AudioContext();
		tracker.silence();
		expect((first as unknown as FakeContext).close).toHaveBeenCalledOnce();
		expect((second as unknown as FakeContext).close).toHaveBeenCalledOnce();
	});

	it('restores the original constructor', () => {
		const original = FakeContext as unknown as new () => AudioContext;
		const host = { AudioContext: original };
		const tracker = trackAudioContexts(host, new EventTarget());
		expect(host.AudioContext).not.toBe(original);
		tracker.restore();
		expect(host.AudioContext).toBe(original);
	});

	it('does nothing without Web Audio', () => {
		const host = {};
		const tracker = trackAudioContexts(host, new EventTarget());
		tracker.silence();
		tracker.restore();
		expect(host).toEqual({});
	});

	describe('gesture unlock', () => {
		const setup = (state: string) => {
			const host = {
				AudioContext: FakeContext as unknown as new () => AudioContext
			};
			const gestures = new EventTarget();
			const tracker = trackAudioContexts(host, gestures, () => true);
			const context = new host.AudioContext() as unknown as FakeContext;
			context.state = state;
			return { gestures, tracker, context };
		};

		it('resumes a suspended context on every trusted gesture until it runs', async () => {
			const { gestures, context } = setup('suspended');
			let attempts = 0;
			context.resume = vi.fn(async () => {
				attempts += 1;
				if (attempts < 3) throw new Error('refused');
				context.state = 'running';
			});
			for (let index = 0; index < 4; index += 1) {
				gestures.dispatchEvent(new Event('touchend'));
				await Promise.resolve();
				await Promise.resolve();
			}
			expect(context.resume).toHaveBeenCalledTimes(3);
		});

		it('ignores a synthetic touchend', () => {
			const host = {
				AudioContext: FakeContext as unknown as new () => AudioContext
			};
			const gestures = new EventTarget();
			trackAudioContexts(host, gestures, () => false);
			const context = new host.AudioContext() as unknown as FakeContext;
			context.state = 'suspended';
			gestures.dispatchEvent(new Event('touchend'));
			expect(context.resume).not.toHaveBeenCalled();
		});

		it('resumes an interrupted context', () => {
			const { gestures, context } = setup('interrupted');
			gestures.dispatchEvent(new Event('click'));
			expect(context.resume).toHaveBeenCalledOnce();
		});

		it('leaves running and closed contexts alone', () => {
			const running = setup('running');
			const closed = setup('closed');
			running.gestures.dispatchEvent(new Event('keydown'));
			closed.gestures.dispatchEvent(new Event('keydown'));
			expect(running.context.resume).not.toHaveBeenCalled();
			expect(closed.context.resume).not.toHaveBeenCalled();
		});

		it('stops listening once restored', () => {
			const { gestures, tracker, context } = setup('suspended');
			tracker.restore();
			gestures.dispatchEvent(new Event('touchend'));
			expect(context.resume).not.toHaveBeenCalled();
		});

		it('stops listening on engines that only read the option object', () => {
			class ObjectOptionsTarget extends EventTarget {
				removeEventListener(
					name: string,
					listener: EventListenerOrEventListenerObject | null,
					options?: boolean | EventListenerOptions
				) {
					super.removeEventListener(
						name,
						listener,
						typeof options === 'boolean' ? { capture: false } : options
					);
				}
			}
			const host = {
				AudioContext: FakeContext as unknown as new () => AudioContext
			};
			const gestures = new ObjectOptionsTarget();
			const tracker = trackAudioContexts(host, gestures, () => true);
			const context = new host.AudioContext() as unknown as FakeContext;
			context.state = 'suspended';
			tracker.restore();
			gestures.dispatchEvent(new Event('touchend'));
			expect(context.resume).not.toHaveBeenCalled();
		});
	});
});
