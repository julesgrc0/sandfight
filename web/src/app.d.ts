declare global {
	namespace App {}
	interface Window {
		Module?: Record<string, unknown>;
		sandfightQuit?: () => void;
	}
}

export {};
