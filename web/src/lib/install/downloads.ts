export type OsKey = 'macos-arm64' | 'macos-x64' | 'linux' | 'windows';

export type Download = {
	os: OsKey;
	label: string;
	archive: string;
	url: string;
	size: number | null;
};

export type MobileKey = 'android' | 'ios';

export type MobilePackage = {
	url: string;
	size: number | null;
};

export type Downloads = {
	tag: string | null;
	publishedAt: string | null;
	items: Download[];
	mobile: Record<MobileKey, MobilePackage | null>;
};

type ReleaseAsset = { name?: unknown; browser_download_url?: unknown; size?: unknown };

type Target = { os: OsKey; label: string; archive: string };

export const targets: Target[] = [
	{ os: 'macos-arm64', label: 'macOS (Apple Silicon)', archive: 'sandfight-macos-arm64.tar.gz' },
	{ os: 'macos-x64', label: 'macOS (Intel)', archive: 'sandfight-macos-x64.tar.gz' },
	{ os: 'linux', label: 'Linux', archive: 'sandfight-linux-x64.tar.gz' },
	{ os: 'windows', label: 'Windows', archive: 'sandfight-windows-x64.zip' }
];

const mobileArchives: Record<MobileKey, string> = {
	android: 'sandfight-android.apk',
	ios: 'sandfight-ios-unsigned.ipa'
};

export const releasesPage = (repo: string): string =>
	`https://github.com/${repo}/releases/latest`;

const isRecord = (value: unknown): value is Record<string, unknown> =>
	typeof value === 'object' && value !== null;

export const toDownloads = (repo: string, release: unknown): Downloads => {
	const fallback = (archive: string) => `${releasesPage(repo)}/download/${archive}`;
	const answered = isRecord(release);
	const body = isRecord(release) ? release : {};
	const assets: ReleaseAsset[] = Array.isArray(body.assets) ? body.assets.filter(isRecord) : [];
	const tag = typeof body.tag_name === 'string' ? body.tag_name : null;
	const publishedAt = typeof body.published_at === 'string' ? body.published_at : null;
	const items = targets.map((target) => {
		const asset = assets.find((candidate) => candidate.name === target.archive);
		const url =
			asset && typeof asset.browser_download_url === 'string'
				? asset.browser_download_url
				: fallback(target.archive);
		const size = asset && typeof asset.size === 'number' ? asset.size : null;
		return { ...target, url, size };
	});
	const published = (archive: string): MobilePackage | null => {
		const asset = assets.find((candidate) => candidate.name === archive);
		if (!asset || typeof asset.browser_download_url !== 'string') return null;
		return {
			url: asset.browser_download_url,
			size: typeof asset.size === 'number' ? asset.size : null
		};
	};
	const mobile = {
		android:
			published(mobileArchives.android) ??
			(answered ? null : { url: fallback(mobileArchives.android), size: null }),
		ios: published(mobileArchives.ios)
	};
	return { tag, publishedAt, items, mobile };
};

export const fetchDownloads = async (
	repo: string,
	token: string | undefined,
	fetcher: typeof fetch = fetch
): Promise<Downloads> => {
	const headers: Record<string, string> = { accept: 'application/vnd.github+json' };
	if (token) headers.authorization = `Bearer ${token}`;
	try {
		const response = await fetcher(`https://api.github.com/repos/${repo}/releases/latest`, {
			headers
		});
		if (!response.ok) return toDownloads(repo, null);
		return toDownloads(repo, await response.json());
	} catch {
		return toDownloads(repo, null);
	}
};

export const formatSize = (bytes: number): string =>
	`${(bytes / (1024 * 1024)).toFixed(1).replace('.', ',')} Mo`;

export const formatDate = (iso: string): string => {
	const date = new Date(iso);
	if (Number.isNaN(date.getTime())) return '';
	const day = String(date.getUTCDate()).padStart(2, '0');
	const month = String(date.getUTCMonth() + 1).padStart(2, '0');
	return `${day}/${month}/${date.getUTCFullYear()}`;
};

export const versionLabel = (downloads: Downloads): string | null => {
	if (!downloads.tag) return null;
	const date = downloads.publishedAt ? formatDate(downloads.publishedAt) : '';
	return date ? `Version ${downloads.tag} du ${date}` : `Version ${downloads.tag}`;
};

export type DetectedOs = 'macos' | 'linux' | 'windows' | 'android' | 'ios' | 'other';

export const detectOs = (platform: string, userAgent: string, touchPoints = 0): DetectedOs => {
	const text = `${platform} ${userAgent}`.toLowerCase();
	if (/android/.test(text)) return 'android';
	if (/iphone|ipad|ipod/.test(text)) return 'ios';
	if (/win/.test(text)) return 'windows';
	if (/mac/.test(text)) return touchPoints > 1 ? 'ios' : 'macos';
	if (/linux|x11|cros/.test(text)) return 'linux';
	return 'other';
};

export const isHighlighted = (os: OsKey, detected: DetectedOs): boolean =>
	detected === 'macos' ? os === 'macos-arm64' : os === detected;

export const mobileOrder = (detected: DetectedOs): MobileKey[] =>
	detected === 'ios' ? ['ios', 'android'] : ['android', 'ios'];
