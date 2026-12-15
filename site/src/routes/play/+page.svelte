<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import X from '@lucide/svelte/icons/x';

	type Phase = 'loading' | 'ready' | 'playing' | 'error';

	let canvas: HTMLCanvasElement;
	let phase = $state<Phase>('loading');
	let progress = $state(0);
	let message = $state('');
	let fullscreen = $state(false);

	const quit = () => {
		location.href = resolve('/');
	};

	function start() {
		phase = 'playing';
		if (!document.fullscreenElement) {
			document.documentElement.requestFullscreen?.().catch(() => {});
		}
		canvas.focus();
	}

	function fail(what: string) {
		message = what;
		phase = 'error';
	}

	function onKeydown(event: KeyboardEvent) {
		if (event.key === 'F3') event.preventDefault();
	}

	function onFullscreenChange() {
		fullscreen = document.fullscreenElement !== null;
	}

	onMount(() => {
		fullscreen = document.fullscreenElement !== null;
		window.addEventListener('keydown', onKeydown, true);
		document.addEventListener('fullscreenchange', onFullscreenChange);

		window.Module = {
			canvas,
			print: (text: string) => console.log(text),
			printErr: (text: string) => console.error(text),
			setStatus: (text: string) => {
				const found = /\((\d+)\/(\d+)\)/.exec(text);
				if (found) progress = Math.round((Number(found[1]) / Number(found[2])) * 100);
			},
			postRun: [
				() => {
					progress = 100;
					if (phase === 'loading') phase = 'ready';
				}
			],
			onAbort: (what: string) => fail(String(what))
		};

		if (!document.querySelector('script[data-sandfight]')) {
			const script = document.createElement('script');
			script.src = `${resolve('/')}game/sandfight.js`;
			script.dataset.sandfight = '';
			script.onerror = () => fail('Impossible de charger le jeu.');
			document.body.appendChild(script);
		}

		return () => {
			window.removeEventListener('keydown', onKeydown, true);
			document.removeEventListener('fullscreenchange', onFullscreenChange);
		};
	});
</script>

<svelte:head>
	<title>Jouer - Sand Fight</title>
</svelte:head>

<div class="fixed inset-0 bg-black">
	<canvas
		id="canvas"
		bind:this={canvas}
		tabindex="-1"
		oncontextmenu={(event) => event.preventDefault()}
		class="block h-full w-full"
	></canvas>

	{#if phase !== 'playing'}
		<div class="absolute inset-0 flex items-center justify-center bg-base-100/90 p-4">
			{#if phase === 'loading'}
				<div class="flex w-full max-w-md flex-col gap-4 text-center">
					<p class="text-2xl">Chargement...</p>
					<progress class="progress progress-primary w-full" value={progress} max="100"
					></progress>
				</div>
			{:else if phase === 'ready'}
				<button class="btn btn-primary btn-lg pixel-shadow" onclick={start}>
					Cliquer pour jouer
				</button>
			{:else}
				<div class="card card-border pixel-shadow bg-base-200">
					<div class="card-body items-center text-center">
						<h2 class="card-title text-error">Erreur</h2>
						<p>{message}</p>
						<button class="btn btn-secondary pixel-shadow" onclick={quit}>
							<ArrowLeft />
							Retour
						</button>
					</div>
				</div>
			{/if}
		</div>
	{/if}

	{#if !fullscreen && phase !== 'error'}
		<button class="btn btn-ghost btn-sm absolute top-2 right-2 opacity-60" onclick={quit}>
			<X size={16} />
			Quitter
		</button>
	{/if}
</div>
