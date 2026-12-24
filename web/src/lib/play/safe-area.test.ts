import { describe, expect, it } from 'vitest';
import { PROBE_STYLE, safeSides } from './safe-area';

describe('safeSides', () => {
	it('reads the four paddings as left, top, right and bottom pixels', () => {
		expect(
			safeSides({
				paddingLeft: '59px',
				paddingTop: '0px',
				paddingRight: '47.5px',
				paddingBottom: '21px'
			})
		).toEqual([59, 0, 47.5, 21]);
	});

	it('drops what a browser cannot measure', () => {
		expect(
			safeSides({ paddingLeft: '', paddingTop: 'auto', paddingRight: '-4px', paddingBottom: '0' })
		).toEqual([0, 0, 0, 0]);
	});
});

describe('PROBE_STYLE', () => {
	it.each(['left', 'top', 'right', 'bottom'])('measures the %s inset, overridable', (side) => {
		expect(PROBE_STYLE).toContain(
			`padding-${side}:var(--sf-safe-${side},env(safe-area-inset-${side},0px))`
		);
	});
});
