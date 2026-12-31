type ContextConstructor = new (options?: AudioContextOptions) => AudioContext;

type AudioHost = { AudioContext?: ContextConstructor };

const capture = { capture: true };
const gestureEvents = ['touchend', 'click', 'keydown'];

const isRunnable = (context: AudioContext) =>
	(context.state as string) === 'suspended' || (context.state as string) === 'interrupted';

export function trackAudioContexts(
	host: AudioHost,
	gestures: EventTarget,
	trusted: (event: Event) => boolean = (event) => event.isTrusted
): { silence: () => void; restore: () => void } {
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
	let silenced = false;
	const resumeAll = (event: Event) => {
		if (silenced || !trusted(event)) return;
		for (const context of contexts) {
			if (isRunnable(context)) void context.resume().catch(() => {});
		}
	};
	for (const name of gestureEvents) gestures.addEventListener(name, resumeAll, capture);
	return {
		silence: () => {
			silenced = true;
			for (const context of contexts) {
				if (context.state !== 'closed') void context.close().catch(() => {});
			}
		},
		restore: () => {
			for (const name of gestureEvents) gestures.removeEventListener(name, resumeAll, capture);
			if (original) host.AudioContext = original;
		}
	};
}
