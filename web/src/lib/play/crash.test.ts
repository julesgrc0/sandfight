import { describe, expect, it } from 'vitest';
import { isGameCrash } from './crash';

describe('isGameCrash', () => {
	it('recognizes a wasm trap', () => {
		expect(isGameCrash(new WebAssembly.RuntimeError('unreachable'))).toBe(true);
	});

	it('ignores anything else', () => {
		expect(isGameCrash(new Error('unreachable'))).toBe(false);
		expect(isGameCrash(new TypeError('unreachable'))).toBe(false);
		expect(isGameCrash(undefined)).toBe(false);
		expect(isGameCrash('unreachable')).toBe(false);
	});
});
