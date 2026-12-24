import { self } from '$app/service-worker';
import { assets, immutable, prerendered } from '$app/manifest';
import { dev, version } from '$app/env';

const cachePrefix = 'sandfight-';
const cacheName = `${cachePrefix}${version}`;

function scopedPath(path: string) {
	return new URL(path, self.registration.scope).pathname;
}

const networkOnlyPaths = new Set([scopedPath('sh'), scopedPath('ps.txt')]);

const pagePaths = prerendered
	.map(({ path }) => scopedPath(path))
	.filter((path) => !networkOnlyPaths.has(path) && !/\.[a-z0-9]+$/i.test(path));

const staticPaths = [
	...immutable.map(({ path }) => scopedPath(path)),
	...assets.filter(({ path }) => !path.startsWith('.')).map(({ path }) => scopedPath(path))
];

const staticPathSet = new Set(staticPaths);
const pagePathSet = new Set(pagePaths);

function isPrecachedRequest(url: URL) {
	return staticPathSet.has(url.pathname);
}

function isPageRequest(request: Request, url: URL) {
	return request.mode === 'navigate' || pagePathSet.has(url.pathname);
}

async function precache() {
	const cache = await caches.open(cacheName);
	await Promise.all(
		[...staticPaths, ...pagePaths].map(async (path) => {
			const response = await fetch(new Request(path, { cache: 'reload' }));
			if (!response.ok) throw new Error(`precache ${path}: ${response.status}`);
			await cache.put(path, response);
		})
	);
}

async function dropOldCaches() {
	const names = await caches.keys();
	await Promise.all(
		names
			.filter((name) => name.startsWith(cachePrefix) && name !== cacheName)
			.map((name) => caches.delete(name))
	);
}

async function cacheFirst(request: Request) {
	const cache = await caches.open(cacheName);
	const cached = await cache.match(request, { ignoreVary: true });
	if (cached) return cached;
	const response = await fetch(request);
	if (response.ok) await cache.put(request, response.clone());
	return response;
}

async function networkFirst(request: Request) {
	const cache = await caches.open(cacheName);
	try {
		const response = await fetch(request);
		if (response.ok && pagePathSet.has(new URL(request.url).pathname)) {
			await cache.put(request, response.clone());
		}
		return response;
	} catch (error) {
		const cached = await cache.match(request, { ignoreSearch: true, ignoreVary: true });
		if (cached) return cached;
		throw error;
	}
}

self.addEventListener('install', (event) => {
	event.waitUntil(precache().then(() => self.skipWaiting()));
});

self.addEventListener('activate', (event) => {
	event.waitUntil(dropOldCaches().then(() => self.clients.claim()));
});

self.addEventListener('fetch', (event) => {
	const { request } = event;
	if (dev || request.method !== 'GET') return;
	const url = new URL(request.url);
	if (url.origin !== self.location.origin) return;
	if (networkOnlyPaths.has(url.pathname)) return;
	if (isPrecachedRequest(url)) {
		event.respondWith(cacheFirst(request));
	} else if (isPageRequest(request, url)) {
		event.respondWith(networkFirst(request));
	}
});
