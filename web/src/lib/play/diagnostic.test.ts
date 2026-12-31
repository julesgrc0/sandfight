import { describe, expect, it } from 'vitest';
import {
	bottomTicks,
	browserVersions,
	diagnosticLines,
	diagnosticRequested,
	touchMark,
	type DiagnosticState
} from './diagnostic';

const IPHONE =
	'Mozilla/5.0 (iPhone; CPU iPhone OS 18_1_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/131.0.6778.73 Mobile/15E148 Safari/604.1';

const STATE: DiagnosticState = {
	window: { width: 785, height: 390 },
	outer: { width: 844, height: 390 },
	screen: { width: 390, height: 844 },
	visual: { width: 785, height: 390, scale: 1.2345 },
	scroll: { x: 0, y: 12.4 },
	container: { width: 785, height: 390 },
	canvas: { x: 0, y: 0, width: 785, height: 390 },
	pixels: { width: 785, height: 390 },
	insets: [59, 0, 0, 21],
	usable: [59, 0, 59, 21],
	covers: true,
	lost: false,
	band: { left: 59, right: 0 },
	repairs: 2,
	reloaded: true,
	touch: { x: 700, y: 300, target: 'CANVAS' },
	browser: 'iOS 18.1.1 CriOS 131.0.6778.73'
};

describe('diagnosticRequested', () => {
	it('only answers to the diag parameter', () => {
		expect(diagnosticRequested('?diag')).toBe(true);
		expect(diagnosticRequested('?theme=noel&diag')).toBe(true);
		expect(diagnosticRequested('')).toBe(false);
		expect(diagnosticRequested('?diagonal')).toBe(false);
	});
});

describe('browserVersions', () => {
	it('keeps only the iOS and CriOS versions', () => {
		expect(browserVersions(IPHONE)).toBe('iOS 18.1.1 CriOS 131.0.6778.73');
	});

	it('marks what the agent does not say', () => {
		expect(browserVersions('Mozilla/5.0 (X11; Linux x86_64) Chrome/141.0')).toBe('iOS ? CriOS ?');
	});
});

describe('diagnosticLines', () => {
	it('lists every measure on its own line', () => {
		expect(diagnosticLines(STATE)).toEqual([
			'fenêtre 785x390',
			'fenêtre externe 844x390',
			'écran 390x844',
			'vue visible 785x390 x 1.23',
			'défilement 0,12',
			'conteneur 785x390',
			'canevas CSS 785x390 a 0,0',
			'canevas px 785x390',
			'marges 59,0,0,21',
			'marges utiles 59,0,59,21',
			'couvre oui',
			'îlot perdu non, réparations 2',
			'bande 59,0',
			'recharge oui',
			'dernier toucher 700,300',
			'cible CANVAS',
			'navigateur iOS 18.1.1 CriOS 131.0.6778.73'
		]);
	});

	it('says when nothing was touched yet', () => {
		const lines = diagnosticLines({ ...STATE, covers: false, lost: true, touch: undefined });
		expect(lines).toContain('couvre non');
		expect(lines).toContain('îlot perdu oui, réparations 2');
		expect(lines).toContain('dernier toucher aucun');
		expect(lines).toContain('cible aucune');
	});
});

describe('touchMark', () => {
	const touch = { clientX: 700.4, clientY: 299.6, pageX: 700.4, pageY: 319.6 };

	it('places the dot in the window and reports the page position', () => {
		expect(touchMark(touch, { tagName: 'CANVAS' })).toEqual({
			left: 700,
			top: 300,
			x: 700,
			y: 320,
			target: 'CANVAS',
			onCanvas: true
		});
	});

	it('tells apart another element or none', () => {
		expect(touchMark(touch, { tagName: 'DIV' })).toMatchObject({
			target: 'DIV',
			onCanvas: false
		});
		expect(touchMark(touch, null)).toMatchObject({ target: 'aucune', onCanvas: false });
	});
});

describe('bottomTicks', () => {
	it('puts a tick every 50 px across the window', () => {
		expect(bottomTicks(200)).toEqual([0, 50, 100, 150, 200]);
		expect(bottomTicks(149)).toEqual([0, 50, 100]);
	});
});
