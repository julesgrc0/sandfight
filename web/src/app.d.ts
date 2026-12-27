import type { SafeArea } from '#lib/play/safe-area.ts';
import type { TextBridge } from '#lib/play/text.ts';

declare global {
	namespace App {}
	interface Window {
		Module?: Record<string, unknown>;
		sandfightQuit?: () => void;
		sandfightResume?: { wanted(): boolean; reload(): boolean };
		sandfightText?: TextBridge;
		sandfightSafeArea?: () => SafeArea;
		sandfightHardware?: { keyboard: boolean };
	}
}
