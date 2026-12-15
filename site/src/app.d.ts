declare global {
	namespace App {}
	interface Window {
		Module?: Record<string, unknown>;
	}
}

export {};
