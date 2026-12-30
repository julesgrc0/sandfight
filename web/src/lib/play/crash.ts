export function isGameCrash(error: unknown): boolean {
	return error instanceof WebAssembly.RuntimeError;
}
