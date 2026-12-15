<script lang="ts">
	import { onMount } from 'svelte';
	import Check from '@lucide/svelte/icons/check';
	import Copy from '@lucide/svelte/icons/copy';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import Bot from '@lucide/svelte/icons/bot';
	import Globe from '@lucide/svelte/icons/globe';
	import Mountain from '@lucide/svelte/icons/mountain';
	import { githubRepo, siteUrl } from '#lib/config.ts';

	type Platform = 'unix' | 'windows';

	let platform = $state<Platform>('unix');
	let origin = $state(siteUrl());
	let copied = $state(false);
	let resetTimer: ReturnType<typeof setTimeout> | undefined;

	const commands: Record<Platform, (base: string) => string> = {
		unix: (base) => `curl -fsSL ${base}/sh | sh`,
		windows: (base) => `irm ${base}/ps | iex`
	};

	const command = $derived(commands[platform](origin));
	const releases = `https://github.com/${githubRepo()}/releases/latest`;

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
		origin = location.origin;
		return () => clearTimeout(resetTimer);
	});
</script>

<section id="installer" class="bg-base-200 px-4 py-20">
	<div class="mx-auto flex max-w-4xl flex-col gap-8">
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
				<pre data-prefix={platform === 'unix' ? '$' : '>'}><code>{command}</code></pre>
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
		<a class="link link-hover inline-flex items-center gap-2" href={releases}>
			<ExternalLink size={16} />
			Téléchargements manuels
		</a>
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
	<div class="toast toast-end">
		<div class="alert alert-success pixel-shadow">
			<span>Commande copiée</span>
		</div>
	</div>
{/if}
