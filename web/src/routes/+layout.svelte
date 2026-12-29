<script lang="ts">
	import '../app.css';
	import { page } from '$app/state';
	import { asset } from '$app/paths';
	import font400 from '@fontsource/pixelify-sans/files/pixelify-sans-latin-400-normal.woff2?url';
	import font700 from '@fontsource/pixelify-sans/files/pixelify-sans-latin-700-normal.woff2?url';
	import { OG_LOCALES, pageOfRoute } from '#lib/i18n/lang.ts';
	import { SITE_URL } from '#lib/config.ts';
	import {
		OG_IMAGE_HEIGHT,
		OG_IMAGE_PATH,
		OG_IMAGE_WIDTH,
		SITE_NAME,
		absoluteUrl,
		alternatesFor,
		gameJsonLd,
		jsonLdScript,
		seoFor
	} from '#lib/seo.ts';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import { startUpdates } from '#lib/updates.ts';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	let updateReady = $state(false);

	$effect(() =>
		startUpdates({
			routeId: () => pageOfRoute(page.route.id),
			onGameUpdate: () => {
				updateReady = true;
			}
		})
	);

	const lang = $derived(page.data.lang);
	const t = $derived(page.data.t);
	const route = $derived(pageOfRoute(page.route.id));
	const seo = $derived(seoFor(route, lang, t));
	const alternates = $derived(seo.noindex ? [] : alternatesFor(SITE_URL, route ?? '/'));
	const canonical = $derived(absoluteUrl(SITE_URL, seo.path));
	const image = absoluteUrl(SITE_URL, OG_IMAGE_PATH);
	const home = $derived(route === '/');
	const structuredData = $derived(jsonLdScript(gameJsonLd(SITE_URL, lang, t)));
</script>

<svelte:head>
	<title>{seo.title}</title>
	<meta name="description" content={seo.description} />
	<link rel="canonical" href={canonical} />
	{#each alternates as alternate (alternate.hreflang)}
		<link rel="alternate" hreflang={alternate.hreflang} href={alternate.href} />
	{/each}
	{#if seo.noindex}
		<meta name="robots" content="noindex, follow" />
	{/if}
	{#if home}
		<link rel="preload" href={font400} as="font" type="font/woff2" crossorigin="anonymous" />
		<link rel="preload" href={font700} as="font" type="font/woff2" crossorigin="anonymous" />
	{/if}
	<meta property="og:type" content="website" />
	<meta property="og:site_name" content={SITE_NAME} />
	<meta property="og:locale" content={OG_LOCALES[lang]} />
	<meta property="og:title" content={seo.title} />
	<meta property="og:description" content={seo.description} />
	<meta property="og:url" content={canonical} />
	<meta property="og:image" content={image} />
	<meta property="og:image:width" content={String(OG_IMAGE_WIDTH)} />
	<meta property="og:image:height" content={String(OG_IMAGE_HEIGHT)} />
	<meta property="og:image:alt" content={t.seo.imageAlt} />
	<meta name="twitter:card" content="summary_large_image" />
	<meta name="twitter:title" content={seo.title} />
	<meta name="twitter:description" content={seo.description} />
	<meta name="twitter:image" content={image} />
	{#if home}
		{@html structuredData}
	{/if}
</svelte:head>

{@render children()}

{#if updateReady}
	<div class="toast toast-center z-50 bottom-[max(1rem,env(safe-area-inset-bottom))]">
		<div class="alert alert-info pixel-shadow" role="alert">
			<span>{t.update.available}</span>
			<button class="btn btn-sm btn-primary" onclick={() => location.reload()}>
				<RefreshCw />
				{t.update.reload}
			</button>
		</div>
	</div>
{/if}
