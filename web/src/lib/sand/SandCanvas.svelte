<script lang="ts">
	import { onMount } from 'svelte';
	import { currentTheme } from '../season';
	import { buildDecor, type Decor } from './decor';
	import { heroLook } from './look';
	import {
		createParticles,
		particleCount,
		shapeOf,
		stepParticles,
		type Particle
	} from './particles';
	import {
		REPEL_RADIUS,
		ROCK,
		countGrains,
		crater,
		createGrid,
		dune,
		evict,
		grainLimit,
		gridSize,
		repel,
		spawn,
		step,
		terrain,
		toCell,
		type Cell
	} from './sand';

	const FRAME_MS = 50;
	const MAX_FRAMES_PER_UPDATE = 3;
	const CRATER_RADIUS = 6;
	const REPEL_PASSES = 2;
	const PARALLAX_PX = 10;
	const PAD_PX = 12;
	const RESIZE_DELAY_MS = 150;

	let sandCanvas: HTMLCanvasElement;
	let decorCanvas: HTMLCanvasElement;

	const parse = (hex: string): number => {
		const value = parseInt(hex.slice(1), 16);
		const r = (value >> 16) & 255;
		const g = (value >> 8) & 255;
		const b = value & 255;
		return (255 << 24) | (b << 16) | (g << 8) | r;
	};

	onMount(() => {
		const sandContext = sandCanvas.getContext('2d');
		const decorContext = decorCanvas.getContext('2d');
		const section = sandCanvas.parentElement;
		if (!sandContext || !decorContext || !section) return;

		const theme = currentTheme(location.search, new Date());
		const look = heroLook(theme);
		const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
		const sandPalette = new Uint32Array(256);
		look.grains.forEach((color, index) => (sandPalette[index + 1] = parse(color)));
		sandPalette[ROCK] = parse(look.rock);
		const particlePalette = look.particleColors.map(parse);

		let width = 0;
		let height = 0;
		let grid: Uint8Array = new Uint8Array(0);
		let sandImage: ImageData;
		let sandPixels: Uint32Array;
		let decor: Decor;
		let decorBase = new Uint32Array(0);
		let decorImage: ImageData;
		let decorPixels: Uint32Array;
		let particles: Particle[] = [];
		let ticks = 0;
		let pointer: Cell | undefined;

		const tick = () => {
			ticks++;
			if (countGrains(grid) < grainLimit(width)) spawn(grid, width, 3, Math.random);
			if (pointer) {
				for (let pass = 0; pass < REPEL_PASSES; pass++) {
					repel(grid, width, height, pointer, REPEL_RADIUS, Math.random);
				}
			}
			grid = step(grid, width, height, Math.random);
			if (pointer) evict(grid, width, height, pointer, REPEL_RADIUS);
			stepParticles(particles, width, height, ticks, pointer, REPEL_RADIUS, Math.random);
		};

		const draw = () => {
			for (let i = 0; i < grid.length; i++) sandPixels[i] = sandPalette[grid[i]];
			sandContext.putImageData(sandImage, 0, 0);
			decorPixels.set(decorBase);
			for (const particle of particles) {
				const color = particlePalette[particle.color];
				for (const [dx, dy] of shapeOf(particle, ticks)) {
					const x = Math.floor(particle.x) + dx;
					const y = Math.floor(particle.y) + dy;
					if (x >= 0 && x < width && y >= 0 && y < height) decorPixels[y * width + x] = color;
				}
			}
			decorContext.putImageData(decorImage, 0, 0);
		};

		const layout = (): boolean => {
			const box = section.getBoundingClientRect();
			const [nextWidth, nextHeight] = gridSize(box.width + PAD_PX * 2, box.height + PAD_PX * 2);
			if (nextWidth === width && nextHeight === height) return false;
			width = nextWidth;
			height = nextHeight;
			for (const canvas of [sandCanvas, decorCanvas]) {
				canvas.width = width;
				canvas.height = height;
			}
			sandImage = sandContext.createImageData(width, height);
			sandPixels = new Uint32Array(sandImage.data.buffer);
			decorImage = decorContext.createImageData(width, height);
			decorPixels = new Uint32Array(decorImage.data.buffer);
			grid = createGrid(width, height);
			terrain(grid, width, height);
			dune(grid, width, height, Math.random);
			decor = buildDecor(theme, width, height);
			const decorColors = decor.palette.map(parse);
			decorBase = new Uint32Array(width * height);
			for (let i = 0; i < decorBase.length; i++) {
				decorBase[i] = decor.cells[i] === 0 ? 0 : decorColors[decor.cells[i]];
			}
			particles = reduced
				? []
				: createParticles(
						look.particle,
						particleCount(look.density, width),
						width,
						height,
						look.particleColors.length,
						Math.random
					);
			if (reduced) for (let i = 0; i < 120; i++) tick();
			return true;
		};

		layout();
		draw();

		let resizeTimer: ReturnType<typeof setTimeout> | undefined;
		const resizeObserver = new ResizeObserver(() => {
			clearTimeout(resizeTimer);
			resizeTimer = setTimeout(() => {
				if (layout()) draw();
			}, RESIZE_DELAY_MS);
		});
		resizeObserver.observe(section);

		if (reduced) {
			return () => {
				clearTimeout(resizeTimer);
				resizeObserver.disconnect();
			};
		}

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
				width,
				height
			);
		};

		const shift = (event: PointerEvent | undefined) => {
			if (!event) {
				sandCanvas.style.transform = '';
				return;
			}
			const box = section.getBoundingClientRect();
			const dx = ((event.clientX - box.left) / box.width - 0.5) * -PARALLAX_PX;
			const dy = ((event.clientY - box.top) / box.height - 0.5) * -PARALLAX_PX;
			sandCanvas.style.transform = `translate(${dx.toFixed(1)}px, ${dy.toFixed(1)}px)`;
		};

		const onMove = (event: PointerEvent) => {
			pointer = cellAt(event);
			shift(event);
		};

		const onDown = (event: PointerEvent) => {
			if ((event.target as Element).closest('a, button')) return;
			const [x, y] = cellAt(event);
			crater(grid, width, height, x, y, CRATER_RADIUS, Math.random, grainLimit(width));
		};

		const onLeave = () => {
			pointer = undefined;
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
		observer.observe(sandCanvas);
		return () => {
			observer.disconnect();
			resizeObserver.disconnect();
			clearTimeout(resizeTimer);
			stop();
			section.removeEventListener('pointermove', onMove);
			section.removeEventListener('pointerdown', onDown);
			section.removeEventListener('pointerleave', onLeave);
		};
	});
</script>

<canvas
	bind:this={decorCanvas}
	class="pointer-events-none absolute -inset-3 h-[calc(100%+1.5rem)] w-[calc(100%+1.5rem)] max-w-none"
	aria-hidden="true"
></canvas>
<canvas
	bind:this={sandCanvas}
	class="pointer-events-none absolute -inset-3 h-[calc(100%+1.5rem)] w-[calc(100%+1.5rem)] max-w-none transition-transform duration-150 ease-out"
	aria-hidden="true"
></canvas>
