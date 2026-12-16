<script lang="ts">
	import '../app.css';
	import { page } from '$app/state';
	import { asset } from '$app/paths';
	import font400 from '@fontsource/pixelify-sans/files/pixelify-sans-latin-400-normal.woff2?url';
	import font700 from '@fontsource/pixelify-sans/files/pixelify-sans-latin-700-normal.woff2?url';
	import { siteUrl } from '#lib/config.ts';
	import {
		OG_IMAGE_HEIGHT,
		OG_IMAGE_PATH,
		OG_IMAGE_WIDTH,
		SITE_NAME,
		absoluteUrl,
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
			routeId: () => page.route.id,
			onGameUpdate: () => {
				updateReady = true;
			}
		})
	);

	const seo = $derived(seoFor(page.route.id));
	const canonical = $derived(absoluteUrl(siteUrl(), seo.path));
	const image = absoluteUrl(siteUrl(), OG_IMAGE_PATH);
	const home = $derived(page.route.id === '/');
	const structuredData = jsonLdScript(gameJsonLd(siteUrl()));
</script>

<svelte:head>
	<title>{seo.title}</title>
	<meta name="description" content={seo.description} />
	<link rel="canonical" href={canonical} />
	{#if seo.noindex}
		<meta name="robots" content="noindex, follow" />
	{/if}
	{#if home}
		<link rel="preload" href={font400} as="font" type="font/woff2" crossorigin="anonymous" />
		<link rel="preload" href={font700} as="font" type="font/woff2" crossorigin="anonymous" />
	{/if}
	<meta property="og:type" content="website" />
	<meta property="og:site_name" content={SITE_NAME} />
	<meta property="og:locale" content="fr_FR" />
	<meta property="og:title" content={seo.title} />
	<meta property="og:description" content={seo.description} />
	<meta property="og:url" content={canonical} />
	<meta property="og:image" content={image} />
	<meta property="og:image:width" content={String(OG_IMAGE_WIDTH)} />
	<meta property="og:image:height" content={String(OG_IMAGE_HEIGHT)} />
	<meta property="og:image:alt" content="Sand Fight : artillerie sur terrain de sable destructible" />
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
	<div class="toast toast-center z-50">
		<div class="alert alert-info pixel-shadow" role="alert">
			<span>Nouvelle version disponible</span>
			<button class="btn btn-sm btn-primary" onclick={() => location.reload()}>
				<RefreshCw />
				Recharger
			</button>
		</div>
	</div>
{/if}
