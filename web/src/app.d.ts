import type { Lang } from '#lib/i18n/lang.ts';
import type { Messages } from '#lib/i18n/index.ts';
import type { Arrival } from '#lib/play/language.ts';
import type { SafeArea } from '#lib/play/safe-area.ts';
import type { TextBridge } from '#lib/play/text.ts';

declare global {
	namespace App {
		interface PageData {
			lang: Lang;
			t: Messages;
		}
	}
	interface Window {
		Module?: Record<string, unknown>;
		sandfightQuit?: () => void;
		sandfightResume?: { wanted(): boolean; reload(): boolean };
		sandfightText?: TextBridge;
		sandfightSafeArea?: () => SafeArea;
		sandfightHardware?: { keyboard: boolean };
		sandfightLanguage?: Arrival;
		sandfightLoadLanguage?: (choice: string) => void;
	}
}
