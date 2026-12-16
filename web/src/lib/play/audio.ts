type ContextConstructor = new (options?: AudioContextOptions) => AudioContext;

type AudioHost = { AudioContext?: ContextConstructor };

export function trackAudioContexts(host: AudioHost): { silence: () => void; restore: () => void } {
	const original = host.AudioContext;
	const contexts: AudioContext[] = [];
	if (original) {
		host.AudioContext = class extends original {
			constructor(options?: AudioContextOptions) {
				super(options);
				contexts.push(this);
			}
		};
	}
	return {
		silence: () => {
			for (const context of contexts) {
				if (context.state !== 'closed') void context.close().catch(() => {});
			}
		},
		restore: () => {
			if (original) host.AudioContext = original;
		}
	};
}
