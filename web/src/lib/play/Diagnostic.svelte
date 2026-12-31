<script lang="ts">
	import { onMount } from 'svelte';
	import {
		bottomTicks,
		browserVersions,
		diagnosticLines,
		touchMark,
		type TouchMark
	} from './diagnostic.ts';
	import { coverLost, islandGap, reachableInsets } from './mobile.ts';
	import { probeSafeArea } from './safe-area.ts';

	type Props = {
		container: HTMLElement;
		canvas: HTMLCanvasElement;
		repairs: number;
		reloaded: boolean;
	};

	let { container, canvas, repairs, reloaded }: Props = $props();

	const KEPT_TOUCHES = 30;
	const STRIPE_STEP = 16;

	let lines = $state<string[]>([]);
	let marks = $state.raw<TouchMark[]>([]);
	let ticks = $state<number[]>([]);
	let width = $state(0);
	let avoided = $state.raw({ left: 0, right: 0, stripes: 0 });

	onMount(() => {
		const safeArea = probeSafeArea(document);
		const read = () => {
			const box = canvas.getBoundingClientRect();
			const insets = safeArea.read();
			const meta = document.querySelector<HTMLMetaElement>('meta[name="viewport"]');
			const view = window.visualViewport;
			const across = window.innerWidth;
			width = Math.max(across, box.width);
			ticks = bottomTicks(width);
			const seen = {
				innerWidth: across,
				innerHeight: window.innerHeight,
				screenWidth: window.screen.width,
				screenHeight: window.screen.height,
				insets
			};
			const usable = window.matchMedia('(pointer: coarse)').matches
				? reachableInsets(seen)
				: insets;
			avoided = {
				left: usable[0] - insets[0],
				right: usable[2] - insets[2],
				stripes: Math.ceil(window.innerHeight / STRIPE_STEP)
			};
			lines = diagnosticLines({
				window: { width: across, height: window.innerHeight },
				outer: { width: window.outerWidth, height: window.outerHeight },
				screen: { width: window.screen.width, height: window.screen.height },
				visual: {
					width: view?.width ?? across,
					height: view?.height ?? window.innerHeight,
					scale: view?.scale ?? 1
				},
				scroll: { x: window.scrollX, y: window.scrollY },
				container: { width: container.clientWidth, height: container.clientHeight },
				canvas: { x: box.x, y: box.y, width: box.width, height: box.height },
				pixels: { width: canvas.width, height: canvas.height },
				insets,
				usable,
				covers: meta?.content.includes('viewport-fit=cover') ?? false,
				lost: coverLost(seen),
				band: islandGap(seen),
				repairs,
				reloaded,
				touch: marks.at(-1),
				browser: browserVersions(navigator.userAgent)
			});
		};
		const onTouch = (event: TouchEvent) => {
			const added = [...event.changedTouches].map((touch) =>
				touchMark(touch, touch.target as Element | null)
			);
			marks = [...marks, ...added].slice(-KEPT_TOUCHES);
			read();
		};
		const options = { capture: true, passive: true };
		window.addEventListener('touchstart', onTouch, options);
		window.addEventListener('resize', read);
		window.visualViewport?.addEventListener('resize', read);
		const timer = setInterval(read, 1000);
		read();

		return () => {
			window.removeEventListener('touchstart', onTouch, options);
			window.removeEventListener('resize', read);
			window.visualViewport?.removeEventListener('resize', read);
			clearInterval(timer);
			safeArea.remove();
		};
	});
</script>

<div data-diagnostic class="pointer-events-none fixed inset-0 z-50 text-sm leading-tight text-white">
	{#each [['left-0', avoided.left], ['right-0', avoided.right]] as const as [side, band] (side)}
		{#if band > 0}
			<div data-avoided class="absolute inset-y-0 overflow-hidden {side}" style:width="{band}px">
				{#each { length: avoided.stripes }, index (index)}
					<div class="mb-2 h-2 bg-white/50"></div>
				{/each}
			</div>
		{/if}
	{/each}

	<div
		class="absolute top-22 left-1/2 grid w-max -translate-x-1/2 grid-cols-2 gap-x-4 bg-black px-2 py-1 text-center">
		{#each lines as line, index (index)}
			<p>{line}</p>
		{/each}
	</div>

	{#each ['top-0 left-0', 'top-0 right-0', 'bottom-0 left-0', 'right-0 bottom-0'] as corner (corner)}
		<div class="absolute size-3 border-2 border-black bg-white {corner}"></div>
	{/each}

	{#each ticks as x (x)}
		<div class="absolute bottom-0 h-4 w-px bg-white" style:left="{x}px"></div>
		<span
			class="absolute bottom-4 bg-black px-px"
			class:-translate-x-full={x > width - 30}
			style:left="{x}px">{x}</span
		>
	{/each}

	{#each marks as mark, index (index)}
		<div
			data-mark={mark.onCanvas ? 'canvas' : 'other'}
			class="absolute size-3 -translate-1/2"
			style:left="{mark.left}px"
			style:top="{mark.top}px"
			style:background={mark.onCanvas ? '#ffd23f' : '#e8453c'}
		></div>
	{/each}
</div>
