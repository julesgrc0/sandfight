<script lang="ts">
	import { onMount } from 'svelte';
	import { beforeNavigate } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import { trackAudioContexts } from '#lib/play/audio.ts';
	import { isGameCrash } from '#lib/play/crash.ts';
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
		reachableInsets,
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
		visiblePage,
		type Phase
	} from '#lib/play/stage.ts';
	import { createTurnReload } from '#lib/play/resume.ts';
	import { probeSafeArea } from '#lib/play/safe-area.ts';
	import { createTextBridge } from '#lib/play/text.ts';
	import { STORAGE_KEY, pageOfRoute, paramOf } from '#lib/i18n/lang.ts';
	import { storedChoice } from '#lib/i18n/choice.ts';
	import {
		GAME_SETTINGS_KEY,
		LANGUAGE_PATIENCE_MS,
		createLanguageLoader,
		gameChoice,
		pageLanguage,
		readLanguageFile,
		withinPatience
	} from '#lib/play/language.ts';

	const capture = { capture: true };

	const t = $derived(page.data.t.play);

	let container = $state() as HTMLDivElement;
	let canvas = $state() as HTMLCanvasElement;
	let surface: HTMLDivElement;
	let phase = $state<Phase>('loading');
	let progress = $state(0);
	let message = $state('');
	let size = $state<{ width: number; height: number }>();
	let diagnostic = $state(false);
	let repairs = $state(0);
	let reloaded = $state(false);
	let turn = $state<Turn>();

	const quit = () => {
		location.href = resolve('/[[lang=lang]]', { lang: paramOf(page.data.lang) });
	};

	beforeNavigate(({ type, to, cancel }) => {
		const action = leaveAction(type, pageOfRoute(to?.route.id ?? null));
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

	function failOnCrash(error: unknown) {
		if (isGameCrash(error)) fail(t.crashed);
	}

	const onError = (event: ErrorEvent) => failOnCrash(event.error);
	const onRejection = (event: PromiseRejectionEvent) => failOnCrash(event.reason);

	onMount(() => {
		window.addEventListener('keydown', onKeydown, capture);
		window.addEventListener('error', onError);
		window.addEventListener('unhandledrejection', onRejection);
		diagnostic = diagnosticRequested(location.search);

		const viewport = document.querySelector<HTMLMetaElement>('meta[name="viewport"]');
		const unlockViewport = viewport ? lockViewport(viewport) : () => {};
		const unblock = blockPageGestures(document);
		const unscroll = lockScroll(document.documentElement, document.body);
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
		const turnReload = createTurnReload({
			storage: {
				getItem: (key) => sessionStorage.getItem(key),
				setItem: (key, value) => sessionStorage.setItem(key, value),
				removeItem: (key) => sessionStorage.removeItem(key)
			},
			reload: () => location.reload(),
			running: () => phase === 'playing'
		});
		reloaded = turnReload.repeated;
		window.sandfightResume = turnReload.bridge;
		const cover = createCoverGuard({
			read: () => {
				if (!coarse.matches || activeField()) return undefined;
				const seen = readView();
				const gap = islandGap(seen);
				turnReload.check(phase !== 'error' && gap.left + gap.right > 0);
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
			const field = activeField();
			const view = {
				width: container.clientWidth,
				height: window.visualViewport?.height ?? window.innerHeight
			};
			if (keyboardOnly(Boolean(field), measured, view)) return;
			if (field && view.width !== measured.width) field.blur();
			measured = view;
			const portrait = orientation.matches;
			const page = visiblePage(
				{ width: container.clientWidth, height: container.clientHeight },
				window.visualViewport
			);
			const scale = stageScale(page, window.screen, portrait, window.devicePixelRatio);
			size = stageSize(page, portrait, scale);
			turn = portrait ? { across: page.width, scale } : undefined;
			if (!field && (window.scrollX || window.scrollY)) window.scrollTo(0, 0);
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
			turnReload.turned();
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
		window.addEventListener('touchend', onTouchEnd, capture);
		window.addEventListener('touchend', cover.request);

		const unsplit = splitLiftedTouches(canvas);
		const unhold = releaseLostButtons(canvas, window);
		const audio = trackAudioContexts(window, window);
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
		window.sandfightSafeArea = () => {
			if (turn) return turnSafeArea(safeArea.read(), turn.scale);
			return coarse.matches ? reachableInsets(readView()) : safeArea.read();
		};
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

		const site = resolve('/[[lang=lang]]', {});
		const address = page.data.lang;
		const loadLanguage = createLanguageLoader({
			system: () => pageLanguage(storedChoice(STORAGE_KEY), address, navigator.languages),
			read: (code) => readLanguageFile(`${site}game/lang/${code}.lang`),
			post: (arrival) => (window.sandfightLanguage = arrival)
		});
		window.sandfightLoadLanguage = (choice) => void loadLanguage(choice);
		let left = false;
		const startGame = () => {
			if (left || document.querySelector('script[data-sandfight]')) return;
			const script = document.createElement('script');
			script.src = `${site}game/sandfight.js`;
			script.dataset.sandfight = '';
			script.onerror = () => fail(t.loadFailed);
			document.body.appendChild(script);
		};
		const language = loadLanguage(gameChoice(storedChoice(GAME_SETTINGS_KEY)));
		void withinPatience(language, LANGUAGE_PATIENCE_MS).then(startGame);

		return () => {
			window.removeEventListener('keydown', onKeydown, capture);
			window.removeEventListener('error', onError);
			window.removeEventListener('unhandledrejection', onRejection);
			window.removeEventListener('touchend', onTouchEnd, capture);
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
			unlockViewport();
			unblock();
			unscroll();
			audio.silence();
			audio.restore();
			delete window.sandfightQuit;
			left = true;
			delete window.sandfightLoadLanguage;
			delete window.sandfightLanguage;
			delete window.sandfightResume;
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
		<div bind:this={surface} dir="ltr" class="relative h-full w-full">
			<canvas
				id="canvas"
				bind:this={canvas}
				tabindex="-1"
				oncontextmenu={(event) => event.preventDefault()}
				class="block h-full w-full touch-none outline-none [image-rendering:pixelated]"
			></canvas>
		</div>

		{#if diagnostic}
			<Diagnostic {container} {canvas} {repairs} {reloaded} />
		{/if}

		{#if phase === 'loading' || phase === 'error'}
			<div
				class="absolute inset-0 flex items-center justify-center bg-base-100/90 p-[max(1rem,env(safe-area-inset-top),env(safe-area-inset-right),env(safe-area-inset-bottom),env(safe-area-inset-left))]"
			>
				{#if phase === 'loading'}
					<div class="flex w-full max-w-md flex-col gap-4 text-center">
						<p class="text-2xl">{t.loading}</p>
						<progress class="progress progress-primary w-full" value={progress} max="100"
						></progress>
					</div>
				{:else}
					<div class="card card-border pixel-shadow bg-base-200">
						<div class="card-body items-center text-center">
							<h2 class="card-title text-error">{t.error}</h2>
							<p>{message}</p>
							<button class="btn btn-secondary pixel-shadow" onclick={quit}>
								<ArrowLeft class="rtl:-scale-x-100" />
								{t.back}
							</button>
						</div>
					</div>
				{/if}
			</div>
		{/if}
	</div>
</div>
