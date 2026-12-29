<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import CloudCheck from '@lucide/svelte/icons/cloud-check';
	import Download from '@lucide/svelte/icons/download';
	import Play from '@lucide/svelte/icons/play';
	import Bot from '@lucide/svelte/icons/bot';
	import Globe from '@lucide/svelte/icons/globe';
	import Mountain from '@lucide/svelte/icons/mountain';
	import SandCanvas from '#lib/sand/SandCanvas.svelte';
	import { downloads } from 'virtual:release';
	import InstallSection from '#lib/install/InstallSection.svelte';
	import { currentTheme, isHoliday, type ThemeName } from '#lib/season.ts';
	import { page } from '$app/state';
	import LanguageSelect from '#lib/i18n/LanguageSelect.svelte';
	import { paramOf } from '#lib/i18n/lang.ts';
	const year = new Date().getFullYear();

	const t = $derived(page.data.t);
	const playHref = $derived(
		resolve('/[[lang=lang]]/play', { lang: paramOf(page.data.lang) })
	);
	const features = $derived([
		{ icon: Mountain, title: t.home.sandTitle, text: t.home.sandText },
		{ icon: Globe, title: t.home.onlineTitle, text: t.home.onlineText },
		{ icon: Bot, title: t.home.botsTitle, text: t.home.botsText }
	]);

	let offlineReady = $state(false);
	let theme = $state<ThemeName>();
	const tagline = $derived(theme && isHoliday(theme) ? t.taglines[theme] : '');

	function play() {
		document.documentElement.requestFullscreen?.().catch(() => {});
		goto(playHref);
	}

	onMount(() => {
		theme = currentTheme(location.search, new Date());
		navigator.serviceWorker?.ready.then(() => {
			offlineReady = true;
		});

		if (location.hash.startsWith('#join=')) {
			location.replace(playHref + location.hash);
		}
	});
</script>

<main>
	<section class="relative flex min-h-dvh items-center justify-center overflow-hidden bg-base-100">
		<SandCanvas />
		<div class="relative z-10 flex flex-col items-center gap-8 pl-[max(1rem,env(safe-area-inset-left))] pr-[max(1rem,env(safe-area-inset-right))] pb-[env(safe-area-inset-bottom)] text-center">
			<h1 class="text-6xl font-bold tracking-wider text-primary drop-shadow-[4px_4px_0_#000] sm:text-8xl">
				SAND FIGHT
			</h1>
			<p class="min-h-8 text-xl font-bold text-primary sm:text-2xl">{tagline}</p>
			<p class="max-w-xl bg-base-100/70 px-3 py-2 text-xl sm:text-2xl">
				{t.home.lead}
			</p>
			<div class="flex flex-col gap-4 sm:flex-row">
				<button class="btn btn-primary btn-lg pixel-shadow" onclick={play}>
					<Play />
					{t.home.play}
				</button>
				<a class="btn btn-secondary btn-lg pixel-shadow" href="#installer">
					<Download />
					{t.home.install}
				</a>
			</div>
			{#if offlineReady}
				<span class="badge badge-lg border-accent bg-base-100 text-base-content pixel-shadow">
					<CloudCheck />
					{t.home.offline}
				</span>
			{/if}
		</div>
	</section>

	<section class="bg-base-100 pl-[max(1rem,env(safe-area-inset-left))] pr-[max(1rem,env(safe-area-inset-right))] py-16">
		<div class="mx-auto grid max-w-4xl gap-6 md:grid-cols-3">
			{#each features as feature (feature.icon)}
				<div class="card card-border pixel-shadow bg-base-100">
					<div class="card-body">
						<feature.icon class="text-primary" size={32} />
						<h3 class="card-title">{feature.title}</h3>
						<p>{feature.text}</p>
					</div>
				</div>
			{/each}
		</div>
	</section>

	<InstallSection {downloads} />
</main>

<footer class="footer footer-center bg-base-300 pt-6 pl-[max(1.5rem,env(safe-area-inset-left))] pr-[max(1.5rem,env(safe-area-inset-right))] pb-[max(1.5rem,env(safe-area-inset-bottom))]">
	<div>
		<LanguageSelect />
	</div>
	<p>
		<a class="link link-hover" href={resolve('/[[lang=lang]]/credits', { lang: paramOf(page.data.lang) })}
			>{t.home.credits}</a
		>
		&middot; Sand Fight {year}
	</p>
</footer>
