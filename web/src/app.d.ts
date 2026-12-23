import type { TextBridge } from '#lib/play/text.ts';

declare global {
	namespace App {}
	interface Window {
		Module?: Record<string, unknown>;
		sandfightQuit?: () => void;
		sandfightText?: TextBridge;
		sandfightHardware?: { keyboard: boolean };
	}
}
