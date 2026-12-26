<script lang="ts">
	import { onMount } from 'svelte';
	import { beforeNavigate } from '$app/navigation';
	import { resolve } from '$app/paths';
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import { trackAudioContexts } from '#lib/play/audio.ts';
	import Diagnostic from '#lib/play/Diagnostic.svelte';
	import { diagnosticRequested } from '#lib/play/diagnostic.ts';
	import { releaseLostButtons } from '#lib/play/buttons.ts';
	import { leaveAction } from '#lib/play/leave.ts';
	import {
		PORTRAIT_QUERY,
		TEXT_FIELDS,
		blockPageGestures,
		createCoverGuard,
		createFullscreenKeeper,
		enterFullscreen,
		islandGap,
		lockScroll,
		lockViewport,
		renewCover,
		splitLiftedTouches
	} from '#lib/play/mobile.ts';
	import {
		raiseStage,
		turnInput,
		turnSafeArea,
		turnTransform,
		type Turn
	} from '#lib/play/quarter-turn.ts';
	import {
		keyboardOnly,
		lockLandscape,
		stageScale,
		stageSize,
		type Phase
	} from '#lib/play/stage.ts';
	import { probeSafeArea } from '#lib/play/safe-area.ts';
	import { createTextBridge } from '#lib/play/text.ts';

	let container = $state() as HTMLDivElement;
	let canvas = $state() as HTMLCanvasElement;
	let surface: HTMLDivElement;
	let phase = $state<Phase>('loading');
	let progress = $state(0);
	let message = $state('');
	let size = $state<{ width: number; height: number }>();
	let diagnostic = $state(false);
	let repairs = $state(0);
	let turn = $state<Turn>();

	const quit = () => {
		location.href = resolve('/');
	};

	beforeNavigate(({ type, to, cancel }) => {
		const action = leaveAction(type, to?.route.id ?? null);
		if (!to || action === 'none') return;
		if (action === 'assign') {
			cancel();
			location.assign(to.url);
		} else {
			location.replace(to.url);
		}
	});

	function fail(what: string) {
		message = what;
		phase = 'error';
	}

	function onKeydown(event: KeyboardEvent) {
		if (event.key === 'F3') event.preventDefault();
	}

	onMount(() => {
		window.addEventListener('keydown', onKeydown, true);
		diagnostic = diagnosticRequested(location.search);

		const viewport = document.querySelector<HTMLMetaElement>('meta[name="viewport"]');
		const unlockViewport = viewport ? lockViewport(viewport) : () => {};
		const unblock = blockPageGestures(document);
		const scrolling = lockScroll(document.documentElement, document.body);
		const safeArea = probeSafeArea(document);
		const orientation = window.matchMedia(PORTRAIT_QUERY);
		const coarse = window.matchMedia('(pointer: coarse)');
		const lockScreen = () => lockLandscape(screen.orientation);
		if (coarse.matches && navigator.userActivation?.isActive) {
			enterFullscreen(document.documentElement, lockScreen);
		}
		const activeField = () => document.activeElement?.closest<HTMLElement>(TEXT_FIELDS);
		const readView = () => ({
			innerWidth: window.innerWidth,
			innerHeight: window.innerHeight,
			screenWidth: window.screen.width,
			screenHeight: window.screen.height,
			insets: safeArea.read()
		});
		let band = { left: 0, right: 0 };
		const banded = () => band.left + band.right > 0;
		const spread = () => {
			if (!coarse.matches) return;
			const seen = readView();
			band = islandGap(seen);
			const shifted = banded();
			Object.assign(container.style, {
				position: shifted ? 'absolute' : '',
				left: shifted ? '0' : '',
				right: shifted ? 'auto' : '',
				width: shifted ? `${seen.innerWidth + band.left + band.right}px` : '',
				height: shifted ? `${seen.innerHeight}px` : ''
			});
			scrolling.hold(shifted);
		};
		const aim = () => {
			if (!activeField()) window.scrollTo(band.left, 0);
		};
		let aiming = 0;
		const aimSoon = () => {
			cancelAnimationFrame(aiming);
			if (banded()) aiming = requestAnimationFrame(aim);
		};
		const cover = createCoverGuard({
			read: () => {
				if (!coarse.matches || activeField()) return undefined;
				const seen = readView();
				const due = islandGap(seen);
				if (due.left !== band.left || due.right !== band.right) measure();
				if (banded()) aim();
				return seen;
			},
			renew: () => {
				if (!viewport) return () => {};
				repairs += 1;
				return renewCover(viewport);
			}
		});
		let measured = { width: 0, height: 0 };
		const measure = () => {
			spread();
			const field = activeField();
			const view = {
				width: container.clientWidth,
				height: window.visualViewport?.height ?? window.innerHeight
			};
			if (keyboardOnly(Boolean(field), measured, view)) return;
			if (field && view.width !== measured.width) field.blur();
			measured = view;
			const portrait = orientation.matches;
			const page = { width: container.clientWidth, height: container.clientHeight };
			const scale = stageScale(page, window.screen, portrait, window.devicePixelRatio);
			size = stageSize(page, portrait, scale);
			turn = portrait ? { across: page.width, scale } : undefined;
			if (window.scrollX !== band.left || window.scrollY) aim();
			aimSoon();
			cover.request();
		};
		let deferred: ReturnType<typeof setTimeout> | undefined;
		const measureSoon = () => {
			clearTimeout(deferred);
			deferred = setTimeout(measure);
		};
		let settling: ReturnType<typeof setTimeout> | undefined;
		const reorient = () => {
			cover.reset();
			measure();
			clearTimeout(settling);
			settling = setTimeout(measure, 300);
		};
		measure();
		const resized = new ResizeObserver(measure);
		resized.observe(container);
		orientation.addEventListener('change', reorient);
		window.addEventListener('resize', measure);
		window.visualViewport?.addEventListener('resize', measure);
		window.addEventListener('focusout', measureSoon);
		const unturn = turnInput(canvas, window, () => turn);
		const onTouchEnd = createFullscreenKeeper(document, document.documentElement, lockScreen);
		window.addEventListener('touchend', onTouchEnd, true);
		window.addEventListener('touchend', cover.request);

		const unsplit = splitLiftedTouches(canvas);
		const unhold = releaseLostButtons(canvas, window);
		const audio = trackAudioContexts(window);
		window.sandfightQuit = quit;
		const text = createTextBridge({
			canvas,
			host: surface,
			document,
			window,
			create: () => document.createElement('input'),
			raise: (lift) => raiseStage(lift, turn)
		});
		window.sandfightText = text.bridge;
		window.sandfightSafeArea = () =>
			turn ? turnSafeArea(safeArea.read(), turn.scale) : safeArea.read();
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
					if (phase === 'loading') {
						phase = 'playing';
						canvas.focus();
					}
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
			window.removeEventListener('touchend', onTouchEnd, true);
			window.removeEventListener('touchend', cover.request);
			orientation.removeEventListener('change', reorient);
			resized.disconnect();
			clearTimeout(settling);
			clearTimeout(deferred);
			window.removeEventListener('resize', measure);
			window.visualViewport?.removeEventListener('resize', measure);
			window.removeEventListener('focusout', measureSoon);
			unsplit();
			unhold();
			unturn();
			cover.remove();
			cancelAnimationFrame(aiming);
			unlockViewport();
			unblock();
			scrolling.release();
			audio.silence();
			audio.restore();
			delete window.sandfightQuit;
			text.remove();
			delete window.sandfightText;
			safeArea.remove();
			delete window.sandfightSafeArea;
		};
	});
</script>

<div
	bind:this={container}
	class="fixed inset-0 touch-none overflow-hidden overscroll-none bg-black select-none [-webkit-touch-callout:none]"
>
	<div
		class="absolute top-0 left-0 h-full w-full origin-top-left"
		style:width={size && `${size.width}px`}
		style:height={size && `${size.height}px`}
		style:transform={turn && turnTransform(turn)}
	>
		<div bind:this={surface} class="relative h-full w-full">
			<canvas
				id="canvas"
				bind:this={canvas}
				tabindex="-1"
				oncontextmenu={(event) => event.preventDefault()}
				class="block h-full w-full touch-none outline-none [image-rendering:pixelated]"
			></canvas>
		</div>

		{#if diagnostic}
			<Diagnostic {container} {canvas} {repairs} />
		{/if}

		{#if phase === 'loading' || phase === 'error'}
			<div
				class="absolute inset-0 flex items-center justify-center bg-base-100/90 p-[max(1rem,env(safe-area-inset-top),env(safe-area-inset-right),env(safe-area-inset-bottom),env(safe-area-inset-left))]"
			>
				{#if phase === 'loading'}
					<div class="flex w-full max-w-md flex-col gap-4 text-center">
						<p class="text-2xl">Chargement...</p>
						<progress class="progress progress-primary w-full" value={progress} max="100"
						></progress>
					</div>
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
	</div>
</div>
