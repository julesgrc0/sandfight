import { describe, expect, it, vi } from 'vitest';
import {
	detectOs,
	fetchDownloads,
	formatDate,
	formatSize,
	isHighlighted,
	mobileOrder,
	releasesPage,
	toDownloads,
	versionLabel
} from './downloads';

const release = {
	tag_name: 'v0.1.0',
	published_at: '2026-12-15T10:00:00Z',
	assets: [
		{
			name: 'sandfight-linux-x64.tar.gz',
			browser_download_url: 'https://example.test/linux',
			size: 5242880
		},
		{ name: 'other.txt', browser_download_url: 'https://example.test/other', size: 1 }
	]
};

describe('toDownloads', () => {
	it('keeps the tag, the date and the contract archives', () => {
		const result = toDownloads('x/y', release);
		expect(result.tag).toBe('v0.1.0');
		expect(result.publishedAt).toBe('2026-12-15T10:00:00Z');
		expect(result.items.map((item) => item.archive)).toEqual([
			'sandfight-macos-arm64.tar.gz',
			'sandfight-macos-x64.tar.gz',
			'sandfight-linux-x64.tar.gz',
			'sandfight-windows-x64.zip'
		]);
		const linux = result.items.find((item) => item.os === 'linux');
		expect(linux?.url).toBe('https://example.test/linux');
		expect(linux?.size).toBe(5242880);
	});

	it('falls back to the latest download links without a release', () => {
		for (const input of [null, undefined, {}, 'oops', { assets: 3 }]) {
			const result = toDownloads('x/y', input);
			expect(result.tag).toBeNull();
			expect(result.publishedAt).toBeNull();
			expect(result.items).toHaveLength(4);
			expect(result.items[0].url).toBe(
				'https://github.com/x/y/releases/latest/download/sandfight-macos-arm64.tar.gz'
			);
			expect(result.items[0].size).toBeNull();
		}
	});

	it('falls back for archives missing from the release', () => {
		const windows = toDownloads('x/y', release).items.find((item) => item.os === 'windows');
		expect(windows?.url).toBe(
			'https://github.com/x/y/releases/latest/download/sandfight-windows-x64.zip'
		);
		expect(windows?.size).toBeNull();
	});
});

describe('fetchDownloads', () => {
	it('sends the token and parses the release', async () => {
		const fetcher = vi.fn(async () => Response.json(release));
		const result = await fetchDownloads('x/y', 'secret', fetcher as unknown as typeof fetch);
		expect(result.tag).toBe('v0.1.0');
		const [url, init] = fetcher.mock.calls[0] as unknown as [string, RequestInit];
		expect(url).toBe('https://api.github.com/repos/x/y/releases/latest');
		expect((init.headers as Record<string, string>).authorization).toBe('Bearer secret');
	});

	it('omits the authorization header without token', async () => {
		const fetcher = vi.fn(async () => Response.json(release));
		await fetchDownloads('x/y', undefined, fetcher as unknown as typeof fetch);
		const [, init] = fetcher.mock.calls[0] as unknown as [string, RequestInit];
		expect((init.headers as Record<string, string>).authorization).toBeUndefined();
	});

	it('falls back on http errors and network failures', async () => {
		const missing = vi.fn(async () => new Response('{}', { status: 404 }));
		expect((await fetchDownloads('x/y', undefined, missing as unknown as typeof fetch)).tag).toBeNull();
		const broken = vi.fn(async () => {
			throw new Error('offline');
		});
		const result = await fetchDownloads('x/y', undefined, broken as unknown as typeof fetch);
		expect(result.tag).toBeNull();
		expect(result.items).toHaveLength(4);
	});
});

describe('formatting', () => {
	it('formats sizes in Mo', () => {
		expect(formatSize(5242880)).toBe('5,0 Mo');
	});

	it('formats dates', () => {
		expect(formatDate('2026-12-15T10:00:00Z')).toBe('15/12/2026');
		expect(formatDate('nope')).toBe('');
	});

	it('builds the version label', () => {
		expect(versionLabel(toDownloads('x/y', release))).toBe('Version v0.1.0 du 15/12/2026');
		expect(versionLabel(toDownloads('x/y', null))).toBeNull();
		expect(versionLabel({ ...toDownloads('x/y', null), tag: 'v1' })).toBe('Version v1');
	});
});

describe('mobile packages', () => {
	const published = {
		...release,
		assets: [
			...release.assets,
			{
				name: 'sandfight-android.apk',
				browser_download_url: 'https://example.test/apk',
				size: 7340032
			},
			{
				name: 'sandfight-ios-unsigned.ipa',
				browser_download_url: 'https://example.test/ipa',
				size: 5242880
			}
		]
	};

	it('keeps the packages of the release', () => {
		expect(toDownloads('x/y', published).mobile).toEqual({
			android: { url: 'https://example.test/apk', size: 7340032 },
			ios: { url: 'https://example.test/ipa', size: 5242880 }
		});
		expect(toDownloads('x/y', published).items).toHaveLength(4);
	});

	it('reports a package as missing when the api answered without it', () => {
		for (const input of [release, {}]) {
			expect(toDownloads('x/y', input).mobile).toEqual({ android: null, ios: null });
		}
		expect(releasesPage('x/y')).toBe('https://github.com/x/y/releases/latest');
	});

	it('keeps the latest download link of the apk when the api did not answer', () => {
		for (const input of [null, undefined, 'oops']) {
			expect(toDownloads('x/y', input).mobile).toEqual({
				android: {
					url: 'https://github.com/x/y/releases/latest/download/sandfight-android.apk',
					size: null
				},
				ios: null
			});
		}
	});

	it('shows the row of the visitor first', () => {
		expect(mobileOrder('android')).toEqual(['android', 'ios']);
		expect(mobileOrder('ios')).toEqual(['ios', 'android']);
		expect(mobileOrder('windows')).toEqual(['android', 'ios']);
	});
});

describe('detectOs', () => {
	it('detects the platform', () => {
		expect(detectOs('Windows', '')).toBe('windows');
		expect(detectOs('', 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)')).toBe('windows');
		expect(detectOs('macOS', '')).toBe('macos');
		expect(detectOs('', 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)')).toBe('macos');
		expect(detectOs('', 'Mozilla/5.0 (X11; Linux x86_64)')).toBe('linux');
		expect(detectOs('', '')).toBe('other');
	});

	it('detects phones and tablets before the desktop they imitate', () => {
		expect(detectOs('Android', '')).toBe('android');
		expect(detectOs('', 'Mozilla/5.0 (Linux; Android 14) Mobile Safari/537.36')).toBe('android');
		expect(detectOs('', 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)')).toBe('ios');
		expect(detectOs('', 'Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X)')).toBe('ios');
		const desktopSafari = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)';
		expect(detectOs('', desktopSafari, 5)).toBe('ios');
		expect(detectOs('', desktopSafari, 0)).toBe('macos');
		expect(detectOs('', 'Mozilla/5.0 (Windows NT 10.0)', 10)).toBe('windows');
	});

	it('highlights Apple Silicon on mac', () => {
		expect(isHighlighted('macos-arm64', 'macos')).toBe(true);
		expect(isHighlighted('macos-x64', 'macos')).toBe(false);
		expect(isHighlighted('linux', 'linux')).toBe(true);
		expect(isHighlighted('windows', 'linux')).toBe(false);
		expect(isHighlighted('windows', 'other')).toBe(false);
	});
});
