import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { creditedPackages, creditSections } from './credits';

const webRoot = resolve(import.meta.dirname, '..', '..');
const repoRoot = resolve(webRoot, '..');

const webDependencies = (): string[] => {
	const manifest = JSON.parse(readFileSync(join(webRoot, 'package.json'), 'utf8'));
	return [...Object.keys(manifest.dependencies ?? {}), ...Object.keys(manifest.devDependencies ?? {})];
};

const rustDependencies = (): string[] => {
	const manifests = [
		...readdirSync(join(repoRoot, 'crates'))
			.map((name) => join(repoRoot, 'crates', name, 'Cargo.toml'))
			.filter((manifest) => existsSync(manifest)),
		join(repoRoot, 'tools', 'xtask', 'Cargo.toml')
	];
	const names = new Set<string>();
	for (const manifest of manifests) {
		let inDependencies = false;
		for (const line of readFileSync(manifest, 'utf8').split('\n')) {
			const section = line.match(/^\[(.+)\]$/);
			if (section) {
				inDependencies = /(^|\.)(dev-|build-)?dependencies$/.test(section[1]);
				continue;
			}
			const key = line.match(/^([A-Za-z0-9_-]+)(\.workspace)?\s*=/);
			if (inDependencies && key && !key[1].startsWith('sf-')) names.add(key[1]);
		}
	}
	return [...names];
};

describe('credits', () => {
	it('lists every direct web dependency', () => {
		const listed = creditedPackages();
		const missing = webDependencies().filter((name) => !listed.includes(name));
		expect(missing).toEqual([]);
	});

	it('lists every direct rust dependency', () => {
		const listed = creditedPackages();
		const dependencies = rustDependencies();
		expect(dependencies.length).toBeGreaterThan(15);
		expect(dependencies.filter((name) => !listed.includes(name))).toEqual([]);
	});

	it('credits each project once', () => {
		const urls = creditSections.flatMap((section) => section.entries.map((entry) => entry.url));
		expect(urls.filter((url, index) => urls.indexOf(url) !== index)).toEqual([]);
	});

	it('gives every entry a license and an https link', () => {
		for (const section of creditSections) {
			for (const entry of section.entries) {
				expect(entry.license.length).toBeGreaterThan(0);
				expect(entry.url.startsWith('https://')).toBe(true);
			}
		}
	});

	it('has unique section ids and package names', () => {
		const ids = creditSections.map((section) => section.id);
		expect(new Set(ids).size).toBe(ids.length);
		const names = creditedPackages();
		expect(new Set(names).size).toBe(names.length);
	});
});
