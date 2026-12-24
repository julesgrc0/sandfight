<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import Download from '@lucide/svelte/icons/download';
	import Check from '@lucide/svelte/icons/check';
	import Copy from '@lucide/svelte/icons/copy';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import Bot from '@lucide/svelte/icons/bot';
	import Globe from '@lucide/svelte/icons/globe';
	import Mountain from '@lucide/svelte/icons/mountain';
	import Play from '@lucide/svelte/icons/play';
	import Smartphone from '@lucide/svelte/icons/smartphone';
	import TabletSmartphone from '@lucide/svelte/icons/tablet-smartphone';
	import { githubRepo, SITE_URL } from '#lib/config.ts';
	import {
		detectOs,
		formatSize,
		isHighlighted,
		mobileOrder,
		releasesPage,
		versionLabel,
		type DetectedOs,
		type Downloads
	} from './downloads.ts';

	type Platform = 'unix' | 'windows';

	let { downloads }: { downloads: Downloads } = $props();

	let platform = $state<Platform>('unix');
	let detected = $state<DetectedOs>('other');
	let origin = $state(SITE_URL);
	let copied = $state(false);
	let resetTimer: ReturnType<typeof setTimeout> | undefined;

	const commands: Record<Platform, (base: string) => string> = {
		unix: (base) => `curl -fsSL ${base}/sh | sh`,
		windows: (base) => `irm ${base}/ps.txt | iex`
	};

	const command = $derived(commands[platform](origin));
	const version = $derived(versionLabel(downloads));
	const releases = releasesPage(githubRepo());
	const onPhone = $derived(detected === 'android' || detected === 'ios');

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
			text: 'Jouez seul contre des bots ou à tour de rôle sur le même écran, de 2 à 4 joueurs.'
		}
	];

	async function copy() {
		await navigator.clipboard.writeText(command);
		copied = true;
		clearTimeout(resetTimer);
		resetTimer = setTimeout(() => (copied = false), 2000);
	}

	onMount(() => {
		origin = location.origin + resolve('/').replace(/\/$/, '');
		const userAgentData = (navigator as Navigator & { userAgentData?: { platform?: string } })
			.userAgentData;
		detected = detectOs(
			userAgentData?.platform ?? '',
			navigator.userAgent,
			navigator.maxTouchPoints
		);
		if (detected === 'windows') platform = 'windows';
		return () => clearTimeout(resetTimer);
	});
</script>

{#snippet computers()}
	<div class="flex flex-col gap-8">
		<h2 class="text-4xl font-bold text-primary">Installer en une commande</h2>
		<div role="tablist" class="tabs tabs-lift">
			<button
				role="tab"
				class="tab"
				class:tab-active={platform === 'unix'}
				onclick={() => (platform = 'unix')}>macOS / Linux</button
			>
			<button
				role="tab"
				class="tab"
				class:tab-active={platform === 'windows'}
				onclick={() => (platform = 'windows')}>Windows</button
			>
		</div>
		<div class="flex flex-col gap-4 sm:flex-row sm:items-stretch">
			<div class="mockup-code pixel-shadow min-w-0 flex-1 bg-base-100">
				<pre class="w-full break-all whitespace-pre-wrap" data-prefix={platform === 'unix' ? '$' : '>'}><code>{command}</code></pre>
			</div>
			<button class="btn btn-secondary pixel-shadow h-auto sm:w-40" onclick={copy}>
				{#if copied}
					<Check />
				{:else}
					<Copy />
				{/if}
				Copier
			</button>
		</div>
		<div class="flex flex-col gap-3">
			<div class="flex flex-wrap gap-3">
				{#each downloads.items as item (item.os)}
					<a
						class="btn pixel-shadow {isHighlighted(item.os, detected) ? 'btn-primary' : 'btn-outline'}"
						href={item.url}
					>
						<Download size={16} />
						{item.os === 'macos-arm64' ? 'Télécharger pour ' : ''}{item.label}
						{#if item.size !== null}
							<span class="opacity-70">{formatSize(item.size)}</span>
						{/if}
					</a>
				{/each}
			</div>
			{#if version}
				<p class="text-sm opacity-70">{version}</p>
			{/if}
		</div>
		<a class="link link-hover inline-flex items-center gap-2" href={releases}>
			<ExternalLink size={16} />
			Téléchargements manuels
		</a>
	</div>
{/snippet}

{#snippet phones()}
	<div class="flex flex-col gap-4">
		<h2 class="text-4xl font-bold text-primary">Sur téléphone et tablette</h2>
		<ul class="list card-border pixel-shadow bg-base-100">
			{#each mobileOrder(detected) as key (key)}
				<li class="list-row flex flex-col items-start gap-3 sm:flex-row sm:items-center">
					{#if key === 'android'}
						{@render android()}
					{:else}
						{@render apple()}
					{/if}
				</li>
			{/each}
		</ul>
	</div>
{/snippet}

{#snippet android()}
	{@const file = downloads.mobile.android}
	<Smartphone class="text-primary" size={32} />
	<div class="flex-1">
		<h3 class="text-xl font-bold">Android</h3>
		<p>
			{file
				? "Autorisez l'installation depuis le navigateur quand Android le demande."
				: "L'application n'est pas encore publiée : jouez dans le navigateur."}
		</p>
	</div>
	{#if file}
		<a class="btn pixel-shadow {detected === 'android' ? 'btn-primary' : 'btn-outline'}" href={file.url}>
			<Download size={16} />
			Télécharger l'APK
			{#if file.size !== null}
				<span class="opacity-70">{formatSize(file.size)}</span>
			{/if}
		</a>
	{:else}
		{@render browser(detected === 'android')}
	{/if}
{/snippet}

{#snippet apple()}
	{@const file = downloads.mobile.ios}
	<TabletSmartphone class="text-primary" size={32} />
	<div class="flex-1">
		<h3 class="text-xl font-bold">iPhone et iPad</h3>
		<p>Jouez dans le navigateur, sans rien installer.</p>
		{#if file}
			<a class="link text-sm opacity-70" href={file.url}>Paquet non signé, à signer vous-même</a>
		{/if}
	</div>
	{@render browser(detected === 'ios')}
{/snippet}

{#snippet browser(highlighted: boolean)}
	<a class="btn pixel-shadow {highlighted ? 'btn-primary' : 'btn-outline'}" href={resolve('/play')}>
		<Play size={16} />
		Jouer dans le navigateur
	</a>
{/snippet}

<section id="installer" class="bg-base-200 pl-[max(1rem,env(safe-area-inset-left))] pr-[max(1rem,env(safe-area-inset-right))] pt-20 pb-[max(5rem,env(safe-area-inset-bottom))]">
	<div class="mx-auto flex max-w-4xl flex-col gap-8">
		{#if onPhone}
			{@render phones()}
			{@render computers()}
		{:else}
			{@render computers()}
			{@render phones()}
		{/if}
		<div class="grid gap-6 pt-8 md:grid-cols-3">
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
	</div>
</section>

{#if copied}
	<div class="toast toast-end right-[max(1rem,env(safe-area-inset-right))] bottom-[max(1rem,env(safe-area-inset-bottom))]">
		<div class="alert alert-success pixel-shadow">
			<span>Commande copiée</span>
		</div>
	</div>
{/if}
