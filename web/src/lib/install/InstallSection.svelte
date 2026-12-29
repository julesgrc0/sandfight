<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import Apple from '@lucide/svelte/icons/apple';
	import Check from '@lucide/svelte/icons/check';
	import Copy from '@lucide/svelte/icons/copy';
	import Download from '@lucide/svelte/icons/download';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import Monitor from '@lucide/svelte/icons/monitor';
	import Play from '@lucide/svelte/icons/play';
	import Smartphone from '@lucide/svelte/icons/smartphone';
	import TabletSmartphone from '@lucide/svelte/icons/tablet-smartphone';
	import Terminal from '@lucide/svelte/icons/terminal';
	import { githubRepo, SITE_URL } from '#lib/config.ts';
	import {
		detectOs,
		formatSize,
		releasesPage,
		versionLabel,
		type DetectedOs,
		type Downloads,
		type MobilePackage,
		type OsKey
	} from './downloads.ts';

	type Platform = 'unix' | 'windows';
	type CardKey = 'windows' | 'macos' | 'linux' | 'android' | 'ios';

	let { downloads }: { downloads: Downloads } = $props();

	const platforms: { key: Platform; label: string }[] = [
		{ key: 'unix', label: 'macOS / Linux' },
		{ key: 'windows', label: 'Windows' }
	];
	const cardKeys: CardKey[] = ['windows', 'macos', 'linux', 'android', 'ios'];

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
	const orderedCards = $derived([
		...cardKeys.filter((key) => key === detected),
		...cardKeys.filter((key) => key !== detected)
	]);

	const positions = [
		'sm:col-span-2 lg:col-span-2',
		'lg:col-span-2',
		'lg:col-span-2',
		'lg:col-span-3',
		'lg:col-span-3'
	];

	const item = (os: OsKey) =>
		downloads.items.find((candidate) => candidate.os === os) as Downloads['items'][number];

	function selectPlatform(next: Platform) {
		platform = next;
		document.getElementById(`tab-${next}`)?.focus();
	}

	function onTabKey(event: KeyboardEvent) {
		const index = platforms.findIndex((entry) => entry.key === platform);
		const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
		if (step !== undefined) {
			event.preventDefault();
			selectPlatform(platforms[(index + step + platforms.length) % platforms.length].key);
		} else if (event.key === 'Home' || event.key === 'End') {
			event.preventDefault();
			selectPlatform(platforms[event.key === 'Home' ? 0 : platforms.length - 1].key);
		}
	}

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

{#snippet button(entry: MobilePackage, label: string, primary: boolean)}
	<a class="btn pixel-shadow {primary ? 'btn-primary' : 'btn-outline'}" href={entry.url}>
		<Download size={16} />
		{label}
		{#if entry.size !== null}
			<span class="opacity-70">{formatSize(entry.size)}</span>
		{/if}
	</a>
{/snippet}

{#snippet browser(primary: boolean)}
	<a class="btn pixel-shadow {primary ? 'btn-primary' : 'btn-outline'}" href={resolve('/play')}>
		<Play size={16} />
		Jouer dans le navigateur
	</a>
{/snippet}

{#snippet card(key: CardKey, position: string)}
	{@const mine = detected === key}
	<div
		class="card card-border pixel-shadow bg-base-100 {position} {mine ? 'border-primary' : ''}"
		data-card={key}
	>
		<div class="card-body">
			<div class="flex items-center justify-between gap-2">
				{#if key === 'windows'}
					<Monitor class="text-primary" size={32} />
				{:else if key === 'macos'}
					<Apple class="text-primary" size={32} />
				{:else if key === 'linux'}
					<Terminal class="text-primary" size={32} />
				{:else if key === 'android'}
					<Smartphone class="text-primary" size={32} />
				{:else}
					<TabletSmartphone class="text-primary" size={32} />
				{/if}
				{#if mine}
					<span class="badge badge-primary">Votre appareil</span>
				{/if}
			</div>
			{#if key === 'windows'}
				<h3 class="card-title">Windows</h3>
				<p>Archive zip à décompresser, puis lancez sandfight.exe.</p>
				<div class="card-actions">{@render button(item('windows'), 'Télécharger', mine)}</div>
			{:else if key === 'macos'}
				<h3 class="card-title">macOS</h3>
				<p>Choisissez la version qui correspond à votre processeur.</p>
				<div class="card-actions">
					{@render button(item('macos-arm64'), 'Apple Silicon', mine)}
					{@render button(item('macos-x64'), 'Intel', false)}
				</div>
			{:else if key === 'linux'}
				<h3 class="card-title">Linux</h3>
				<p>Archive tar.gz pour processeurs x86_64.</p>
				<div class="card-actions">{@render button(item('linux'), 'Télécharger', mine)}</div>
			{:else if key === 'android'}
				{@const file = downloads.mobile.android}
				<h3 class="card-title">Android</h3>
				<p>
					{file
						? "Autorisez l'installation depuis le navigateur quand Android le demande."
						: "L'application n'est pas encore publiée : jouez dans le navigateur."}
				</p>
				<div class="card-actions">
					{#if file}
						{@render button(file, "Télécharger l'APK", mine)}
					{:else}
						{@render browser(mine)}
					{/if}
				</div>
			{:else}
				{@const file = downloads.mobile.ios}
				<h3 class="card-title">iPhone et iPad</h3>
				<p>Jouez dans le navigateur, sans rien installer.</p>
				<div class="card-actions">{@render browser(mine)}</div>
				{#if file}
					<a class="link text-sm opacity-70" href={file.url}>Paquet non signé, à signer vous-même</a>
				{/if}
			{/if}
		</div>
	</div>
{/snippet}

<section id="installer" class="bg-base-200 pl-[max(1rem,env(safe-area-inset-left))] pr-[max(1rem,env(safe-area-inset-right))] pt-20 pb-[max(5rem,env(safe-area-inset-bottom))]">
	<div class="mx-auto flex max-w-4xl flex-col gap-8">
		<div class="flex flex-col gap-2">
			<h2 class="text-4xl font-bold text-primary">Installer Sand Fight</h2>
			{#if version}
				<p class="text-sm opacity-70">{version}</p>
			{/if}
		</div>
		<div class="grid gap-6 sm:grid-cols-2 lg:grid-cols-6">
			{#each orderedCards as key, index (key)}
				{@render card(key, positions[index])}
			{/each}
		</div>
		<div class="flex flex-col gap-4">
			<h3 class="text-2xl font-bold text-primary">En ligne de commande</h3>
			<div role="tablist" aria-label="Système" class="tabs tabs-lift">
				{#each platforms as entry (entry.key)}
					<button
						role="tab"
						id="tab-{entry.key}"
						class="tab"
						class:tab-active={platform === entry.key}
						aria-selected={platform === entry.key}
						aria-controls="install-command"
						tabindex={platform === entry.key ? 0 : -1}
						onclick={() => (platform = entry.key)}
						onkeydown={onTabKey}>{entry.label}</button
					>
				{/each}
			</div>
			<div
				role="tabpanel"
				id="install-command"
				aria-labelledby="tab-{platform}"
				class="flex flex-col gap-4 sm:flex-row sm:items-stretch"
			>
				<div class="mockup-code pixel-shadow min-w-0 flex-1 bg-base-100">
					<pre class="w-full pl-[calc(2rem+2ch)] indent-[calc(-2rem-2ch)] whitespace-pre-wrap [overflow-wrap:anywhere]" data-prefix={platform === 'unix' ? '$' : '>'}><code>{command}</code></pre>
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
		</div>
		<a class="link link-hover inline-flex items-center gap-2" href={releases}>
			<ExternalLink size={16} />
			Toutes les versions
		</a>
	</div>
</section>

{#if copied}
	<div class="toast toast-end right-[max(1rem,env(safe-area-inset-right))] bottom-[max(1rem,env(safe-area-inset-bottom))]">
		<div class="alert alert-success pixel-shadow">
			<span>Commande copiée</span>
		</div>
	</div>
{/if}
