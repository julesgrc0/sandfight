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
	import { currentTheme, taglineOf } from '#lib/season.ts';
	const year = new Date().getFullYear();

	const features = [
		{
			icon: Mountain,
			title: 'Sable destructible',
			text: 'Chaque tir creuse le terrain. Le sable s\'effondre, les liquides coulent, rien n\'est garanti.'
		},
		{
			icon: Globe,
			title: 'En ligne, pair à pair',
			text: 'Hébergez avec un code ou un lien, vos amis rejoignent directement depuis le navigateur ou l\'application.'
		},
		{
			icon: Bot,
			title: 'Bots et partie locale',
			text: 'Jouez seul contre des bots ou à tour de rôle sur le même écran, de 2 à 8 joueurs.'
		}
	];

	let offlineReady = $state(false);
	let tagline = $state('');

	function play() {
		document.documentElement.requestFullscreen?.().catch(() => {});
		goto(resolve('/play'));
	}

	onMount(() => {
		tagline = taglineOf(currentTheme(location.search, new Date()));
		navigator.serviceWorker?.ready.then(() => {
			offlineReady = true;
		});

		if (location.hash.startsWith('#join=')) {
			location.replace(resolve('/play') + location.hash);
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
				Artillerie sur terrain de sable destructible. De 2 à 8 joueurs, en ligne ou contre des
				bots.
			</p>
			<div class="flex flex-col gap-4 sm:flex-row">
				<button class="btn btn-primary btn-lg pixel-shadow" onclick={play}>
					<Play />
					Jouer
				</button>
				<a class="btn btn-secondary btn-lg pixel-shadow" href="#installer">
					<Download />
					Installer
				</a>
			</div>
			{#if offlineReady}
				<span class="badge badge-lg border-accent bg-base-100 text-base-content pixel-shadow">
					<CloudCheck />
					Disponible hors ligne
				</span>
			{/if}
		</div>
	</section>

	<section class="bg-base-100 pl-[max(1rem,env(safe-area-inset-left))] pr-[max(1rem,env(safe-area-inset-right))] py-16">
		<div class="mx-auto grid max-w-4xl gap-6 md:grid-cols-3">
			{#each features as feature (feature.title)}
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
	<p>
		<a class="link link-hover" href={resolve('/credits')}>Crédits</a>
		&middot; Sand Fight {year}
	</p>
</footer>
