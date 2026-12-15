import { describe, expect, it } from 'vitest';
import { renderInstallScript, textResponse } from './render';
import installSh from './install.sh?raw';
import installPs1 from './install.ps1?raw';

describe('renderInstallScript', () => {
	it('replaces every placeholder', () => {
		expect(renderInstallScript('a __REPO__ b __REPO__', 'x/y')).toBe('a x/y b x/y');
	});

	it('leaves no placeholder in the shipped scripts', () => {
		expect(renderInstallScript(installSh, 'x/y')).not.toContain('__REPO__');
		expect(renderInstallScript(installPs1, 'x/y')).not.toContain('__REPO__');
		expect(renderInstallScript(installSh, 'x/y')).toContain('REPO="x/y"');
	});

	it('ships scripts without comments', () => {
		expect(installSh.replace(/^#!\/bin\/sh\n/, '')).not.toMatch(/^\s*#/m);
		expect(installSh.startsWith('#!/bin/sh\n')).toBe(true);
		expect(installPs1).not.toMatch(/^\s*#/m);
	});
});

describe('textResponse', () => {
	it('is plain text utf-8', () => {
		expect(textResponse('x').headers.get('content-type')).toBe('text/plain; charset=utf-8');
	});
});
