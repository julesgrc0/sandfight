<script lang="ts">
	import { onMount } from 'svelte';
	import { GRAIN_COLORS, ROCK, ROCK_COLOR, createGrid, spawn, step, terrain } from './sand';

	const WIDTH = 160;
	const HEIGHT = 90;
	const FRAME_MS = 50;

	let canvas: HTMLCanvasElement;

	const parse = (hex: string): number => {
		const value = parseInt(hex.slice(1), 16);
		const r = (value >> 16) & 255;
		const g = (value >> 8) & 255;
		const b = value & 255;
		return (255 << 24) | (b << 16) | (g << 8) | r;
	};

	onMount(() => {
		const context = canvas.getContext('2d');
		if (!context) return;
		const palette = new Uint32Array(256);
		GRAIN_COLORS.forEach((color, index) => (palette[index + 1] = parse(color)));
		palette[ROCK] = parse(ROCK_COLOR);
		const image = context.createImageData(WIDTH, HEIGHT);
		const pixels = new Uint32Array(image.data.buffer);
		let grid = createGrid(WIDTH, HEIGHT);
		terrain(grid, WIDTH, HEIGHT);

		const draw = () => {
			for (let i = 0; i < grid.length; i++) pixels[i] = palette[grid[i]];
			context.putImageData(image, 0, 0);
		};

		const tick = () => {
			spawn(grid, WIDTH, 3, Math.random);
			grid = step(grid, WIDTH, HEIGHT, Math.random);
			draw();
		};

		draw();
		const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
		if (reduced) {
			for (let i = 0; i < 120; i++) tick();
			return;
		}

		let timer: ReturnType<typeof setInterval> | undefined;
		const start = () => {
			if (timer === undefined) timer = setInterval(tick, FRAME_MS);
		};
		const stop = () => {
			clearInterval(timer);
			timer = undefined;
		};
		const observer = new IntersectionObserver(([entry]) => (entry.isIntersecting ? start() : stop()));
		observer.observe(canvas);
		return () => {
			observer.disconnect();
			stop();
		};
	});
</script>

<canvas
	bind:this={canvas}
	width={WIDTH}
	height={HEIGHT}
	class="absolute inset-0 h-full w-full opacity-70"
	aria-hidden="true"
></canvas>
