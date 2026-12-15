<script lang="ts">
	import { onMount } from 'svelte';
	import {
		GRAIN_COLORS,
		ROCK,
		ROCK_COLOR,
		MAX_GRAINS,
		countGrains,
		crater,
		createGrid,
		pour,
		segment,
		spawn,
		step,
		terrain,
		toCell,
		type Cell
	} from './sand';

	const WIDTH = 160;
	const HEIGHT = 90;
	const FRAME_MS = 50;
	const MAX_FRAMES_PER_UPDATE = 3;
	const CRATER_RADIUS = 6;
	const STREAM_PER_TICK = 3;
	const PARALLAX_PX = 10;
	const PAD_PX = 12;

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
		const section = canvas.parentElement;
		if (!context || !section) return;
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
			if (countGrains(grid) < MAX_GRAINS) spawn(grid, WIDTH, 3, Math.random);
			grid = step(grid, WIDTH, HEIGHT, Math.random);
		};

		draw();
		const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
		if (reduced) {
			for (let i = 0; i < 120; i++) tick();
			draw();
			return;
		}

		let hovered: Cell | undefined;

		const cellAt = (event: PointerEvent): Cell => {
			const box = section.getBoundingClientRect();
			return toCell(
				event.clientX,
				event.clientY,
				{
					left: box.left - PAD_PX,
					top: box.top - PAD_PX,
					width: box.width + PAD_PX * 2,
					height: box.height + PAD_PX * 2
				},
				WIDTH,
				HEIGHT
			);
		};

		const shift = (event: PointerEvent | undefined) => {
			if (!event) {
				canvas.style.transform = '';
				return;
			}
			const box = section.getBoundingClientRect();
			const dx = ((event.clientX - box.left) / box.width - 0.5) * -PARALLAX_PX;
			const dy = ((event.clientY - box.top) / box.height - 0.5) * -PARALLAX_PX;
			canvas.style.transform = `translate(${dx.toFixed(1)}px, ${dy.toFixed(1)}px)`;
		};

		const onMove = (event: PointerEvent) => {
			const cell = cellAt(event);
			const path = hovered ? segment(hovered[0], hovered[1], cell[0], cell[1]) : [cell];
			pour(grid, WIDTH, HEIGHT, path, Math.random);
			hovered = cell;
			shift(event);
		};

		const onDown = (event: PointerEvent) => {
			if ((event.target as Element).closest('a, button')) return;
			const [x, y] = cellAt(event);
			crater(grid, WIDTH, HEIGHT, x, y, CRATER_RADIUS, Math.random);
		};

		const onLeave = () => {
			hovered = undefined;
			shift(undefined);
		};

		section.addEventListener('pointermove', onMove);
		section.addEventListener('pointerdown', onDown);
		section.addEventListener('pointerleave', onLeave);

		let frame: number | undefined;
		let last = 0;
		let carry = 0;

		const loop = (now: number) => {
			carry += now - last;
			last = now;
			let steps = 0;
			while (carry >= FRAME_MS && steps < MAX_FRAMES_PER_UPDATE) {
				tick();
				if (hovered) pour(grid, WIDTH, HEIGHT, [hovered], Math.random);
				carry -= FRAME_MS;
				steps++;
			}
			if (steps === MAX_FRAMES_PER_UPDATE) carry = 0;
			if (steps > 0) draw();
			frame = requestAnimationFrame(loop);
		};
		const start = () => {
			if (frame !== undefined) return;
			last = performance.now();
			carry = 0;
			frame = requestAnimationFrame(loop);
		};
		const stop = () => {
			if (frame !== undefined) cancelAnimationFrame(frame);
			frame = undefined;
		};
		const observer = new IntersectionObserver(([entry]) => (entry.isIntersecting ? start() : stop()));
		observer.observe(canvas);
		return () => {
			observer.disconnect();
			stop();
			section.removeEventListener('pointermove', onMove);
			section.removeEventListener('pointerdown', onDown);
			section.removeEventListener('pointerleave', onLeave);
		};
	});
</script>

<canvas
	bind:this={canvas}
	width={WIDTH}
	height={HEIGHT}
	class="pointer-events-none absolute -inset-3 h-[calc(100%+1.5rem)] w-[calc(100%+1.5rem)] max-w-none opacity-70 transition-transform duration-150 ease-out"
	aria-hidden="true"
></canvas>
