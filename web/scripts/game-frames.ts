import { existsSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { crc32, deflateSync, inflateSync } from 'node:zlib';
import { chromium, type Browser, type CDPSession, type Page } from 'playwright';

export type FrameCounts = { draws: number; textures: number; programs: number };
export type Shot = { name: string; png: Buffer; counts: FrameCounts };
export type Size = { width: number; height: number };
export type OpenOptions = {
	query: string;
	touch?: boolean;
	settings?: object;
	capture?: Size;
	viewport?: Size;
	pads?: boolean;
	density?: number;
	prepare?: (page: Page) => Promise<void>;
};
export type Pad = {
	name: string;
	x: number;
	y: number;
	width: number;
	height: number;
	idle: boolean;
};
export type SceneState = {
	frame: number;
	x: number;
	y: number;
	start: number | null;
	done: boolean;
};
export type Picture = { width: number; height: number; data: Buffer };
export type Difference = {
	pixels: number;
	share: number;
	highest: number;
	left: number;
	right: number;
	top: number;
	bottom: number;
	mask: Uint8Array;
};

type Clock = { waiting(): number; step(frames: number): FrameCounts[] };

declare global {
	interface Window {
		__clock: Clock;
		sandfightScene?: SceneState;
		sandfightPads?: Pad[];
		sandfightSafeArea?: () => number[];
	}
}

export const gameErrors: string[] = [];

const DESKTOP = { width: 1280, height: 720 };
const PHONE = { width: 844, height: 390 };
const CLOCK_DATE = Date.UTC(2026, 4, 15, 12);
const RESIZE_MILLISECONDS = 100;
const RESIZE_FRAMES = 10;
const RESIZE_ATTEMPTS = 30;
const GAME_START_MILLISECONDS = 120000;

export function serve(root: string): { origin: string; stop(): void } {
	const folder = resolve(root);
	if (!existsSync(join(folder, 'play.html'))) {
		throw new Error(`site construit introuvable : ${folder}`);
	}
	const server = Bun.serve({
		hostname: '127.0.0.1',
		port: 0,
		fetch(request: Request) {
			const path = decodeURIComponent(new URL(request.url).pathname);
			const wanted = [path, `${path}.html`, join(path, 'index.html')]
				.map((name) => join(folder, name))
				.find((name) => existsSync(name) && statSync(name).isFile());
			if (!wanted) return new Response('introuvable', { status: 404 });
			return new Response(Bun.file(wanted), { headers: { 'Cache-Control': 'no-store' } });
		}
	});
	return {
		origin: `http://127.0.0.1:${server.port}`,
		stop: () => {
			server.stop(true);
		}
	};
}

export async function launch(): Promise<Browser> {
	return chromium.launch({
		executablePath: process.env.CHROMIUM_PATH || undefined,
		args: ['--autoplay-policy=no-user-gesture-required', '--use-gl=angle', '--use-angle=swiftshader']
	});
}

function virtualClock(date: number) {
	let now = 1000;
	let seed = 0x2545f491;
	const random = () => {
		seed ^= seed << 13;
		seed ^= seed >>> 17;
		seed ^= seed << 5;
		return (seed >>> 0) / 4294967296;
	};
	performance.now = () => now;
	Date.now = () => date + Math.floor(now);
	Math.random = random;
	Crypto.prototype.getRandomValues = function <T extends ArrayBufferView | null>(target: T): T {
		if (target) {
			const bytes = new Uint8Array(target.buffer, target.byteOffset, target.byteLength);
			for (let i = 0; i < bytes.length; i++) bytes[i] = Math.floor(random() * 256);
		}
		return target;
	};
	const queue = new Map<number, FrameRequestCallback>();
	let next = 1;
	window.requestAnimationFrame = (callback) => {
		queue.set(next, callback);
		return next++;
	};
	window.cancelAnimationFrame = (id) => {
		queue.delete(id);
	};
	const counts: FrameCounts = { draws: 0, textures: 0, programs: 0 };
	const wrap = (prototype: object, name: string, slot: keyof FrameCounts) => {
		const methods = prototype as Record<string, (...args: unknown[]) => unknown>;
		const original = methods[name];
		if (typeof original !== 'function') return;
		methods[name] = function (this: unknown, ...args: unknown[]) {
			counts[slot] += 1;
			return original.apply(this, args);
		};
	};
	for (const context of [WebGLRenderingContext, WebGL2RenderingContext]) {
		for (const name of [
			'drawArrays',
			'drawElements',
			'drawArraysInstanced',
			'drawElementsInstanced'
		]) {
			wrap(context.prototype, name, 'draws');
		}
		wrap(context.prototype, 'bindTexture', 'textures');
		wrap(context.prototype, 'useProgram', 'programs');
	}
	window.__clock = {
		waiting: () => queue.size,
		step(frames) {
			const seen: FrameCounts[] = [];
			for (let i = 0; i < frames; i++) {
				now += 1000 / 60;
				const due = [...queue.values()];
				queue.clear();
				counts.draws = counts.textures = counts.programs = 0;
				for (const callback of due) callback(now);
				seen.push({ ...counts });
			}
			return seen;
		}
	};
}

function stayWindowed() {
	Element.prototype.requestFullscreen = () => Promise.resolve();
}

async function started(page: Page) {
	await page.waitForFunction(() => document.querySelector('progress') === null, null, {
		polling: 50,
		timeout: GAME_START_MILLISECONDS
	});
	await page.waitForFunction(() => window.__clock.waiting() > 0, null, {
		polling: 20,
		timeout: GAME_START_MILLISECONDS
	});
}

export class GamePage {
	private constructor(
		private readonly page: Page,
		private readonly session: CDPSession | undefined,
		private readonly capture: Size | undefined,
		readonly logs: string[]
	) {}

	static async open(browser: Browser, origin: string, options: OpenOptions): Promise<GamePage> {
		const page = await browser.newPage(
			options.touch
				? {
						locale: 'fr-FR',
						viewport: options.viewport ?? PHONE,
						deviceScaleFactor: options.density ?? 1,
						hasTouch: true,
						isMobile: true
					}
				: { locale: 'fr-FR', viewport: options.viewport ?? DESKTOP }
		);
		const address = `${origin}/play${options.query}`;
		const logs: string[] = [];
		page.on('pageerror', (error) => gameErrors.push(`${address} : ${error.message}`));
		page.on('crash', () => gameErrors.push(`${address} : la page a planté`));
		page.on('console', (message) => {
			const text = message.text();
			logs.push(text);
			if (message.type() === 'error' || text.startsWith('WARNING: SHADER')) {
				gameErrors.push(`${address} : ${text}`);
			}
		});
		await page.addInitScript(virtualClock, CLOCK_DATE);
		await page.addInitScript(stayWindowed);
		if (options.pads) await page.addInitScript(() => void (window.sandfightPads = []));
		if (options.settings) {
			await page.addInitScript(
				(text) => localStorage.setItem('sandfight.settings', text),
				JSON.stringify(options.settings)
			);
		}
		await options.prepare?.(page);
		await page.goto(address, { timeout: GAME_START_MILLISECONDS });
		await started(page);
		const session = options.touch ? await page.context().newCDPSession(page) : undefined;
		return new GamePage(page, session, options.capture, logs);
	}

	step(frames: number): Promise<FrameCounts[]> {
		return this.page.evaluate((count) => window.__clock.step(count), frames);
	}

	private canvasSize(): Promise<Size> {
		return this.page.evaluate(() => {
			const canvas = document.querySelector<HTMLCanvasElement>('canvas#canvas')!;
			return { width: canvas.width, height: canvas.height };
		});
	}

	async resize(size: Size): Promise<void> {
		await this.page.setViewportSize(size);
		for (let attempt = 0; attempt < RESIZE_ATTEMPTS; attempt++) {
			await this.page.waitForTimeout(RESIZE_MILLISECONDS);
			await this.step(RESIZE_FRAMES);
			const canvas = await this.canvasSize();
			if (canvas.width === size.width && canvas.height === size.height) return;
		}
		throw new Error(`la page ne prend pas la taille ${size.width}x${size.height}`);
	}

	async inset(sides: Record<string, number>): Promise<void> {
		await this.page.evaluate((entries) => {
			for (const [side, value] of Object.entries(entries)) {
				document.documentElement.style.setProperty(`--sf-safe-${side}`, `${value}px`);
			}
		}, sides);
		await this.step(30);
	}

	async turn(size: Size, frames: number): Promise<void> {
		await this.page.setViewportSize(size);
		await this.page.waitForTimeout(RESIZE_MILLISECONDS * 6);
		await this.step(frames);
	}

	async reloadedBy(size: Size): Promise<void> {
		let loaded = false;
		const onLoad = () => (loaded = true);
		this.page.once('load', onLoad);
		await this.page.setViewportSize(size);
		for (let attempt = 0; !loaded && attempt < RESIZE_ATTEMPTS * 3; attempt++) {
			await this.page.waitForTimeout(RESIZE_MILLISECONDS);
			await this.step(RESIZE_FRAMES).catch(() => []);
		}
		if (!loaded) throw new Error(`aucun rechargement à la taille ${size.width}x${size.height}`);
		await started(this.page);
	}

	async hold(x: number, y: number, frames: number): Promise<void> {
		await this.fingers('touchStart', [{ x, y }]);
		await this.step(frames);
	}

	async release(): Promise<void> {
		await this.lift();
		await this.step(40);
	}

	safeArea(): Promise<number[]> {
		return this.page.evaluate(() => window.sandfightSafeArea!());
	}

	async shot(name: string): Promise<Shot> {
		const viewport = this.page.viewportSize();
		if (this.capture) await this.resize(this.capture);
		const shot = await this.picture(name);
		if (this.capture && viewport) await this.resize(viewport);
		return shot;
	}

	scene(): Promise<SceneState | undefined> {
		return this.page.evaluate(() => window.sandfightScene);
	}

	async picture(name: string): Promise<Shot> {
		const { data, counts } = await this.page.evaluate(() => {
			const [counts] = window.__clock.step(1);
			const canvas = document.querySelector<HTMLCanvasElement>('canvas#canvas')!;
			return { data: canvas.toDataURL('image/png'), counts };
		});
		return { name, png: Buffer.from(data.slice(data.indexOf(',') + 1), 'base64'), counts };
	}

	async down(name: string): Promise<void> {
		await this.page.keyboard.down(name);
	}

	async up(name: string): Promise<void> {
		await this.page.keyboard.up(name);
	}

	async key(name: string): Promise<void> {
		await this.down(name);
		await this.step(3);
		await this.up(name);
		await this.step(3);
	}

	async hover(x: number, y: number): Promise<void> {
		await this.page.mouse.move(x, y);
	}

	async drag(
		points: { x: number; y: number }[],
		button: 'left' | 'right' | 'middle' = 'left'
	): Promise<void> {
		const [start, ...rest] = points;
		await this.hover(start.x, start.y);
		await this.step(2);
		await this.page.mouse.down({ button });
		await this.step(2);
		for (const point of rest) {
			await this.hover(point.x, point.y);
			await this.step(2);
		}
		await this.page.mouse.up({ button });
		await this.step(3);
	}

	async wheel(delta: number): Promise<void> {
		await this.page.mouse.wheel(0, delta);
	}

	async click(x: number, y: number): Promise<void> {
		await this.hover(x, y);
		await this.step(2);
		await this.page.mouse.down();
		await this.step(3);
		await this.page.mouse.up();
		await this.step(45);
	}

	async press(x: number, y: number): Promise<void> {
		await this.fingers('touchStart', [{ x, y }]);
		await this.step(3);
	}

	async fingers(type: 'touchStart' | 'touchEnd', touchPoints: { x: number; y: number }[]) {
		if (!this.session) throw new Error("la page n'est pas tactile");
		await this.session.send('Input.dispatchTouchEvent', { type, touchPoints });
	}

	pads(): Promise<Pad[]> {
		return this.page.evaluate(() => window.sandfightPads ?? []);
	}

	async instantTap(x: number, y: number): Promise<void> {
		await this.page.evaluate(
			([clientX, clientY]) => {
				const canvas = document.querySelector('canvas#canvas')!;
				const finger = new Touch({ identifier: 77, target: canvas, clientX, clientY });
				const fire = (type: string, live: Touch[]) =>
					canvas.dispatchEvent(
						new TouchEvent(type, {
							touches: live,
							targetTouches: live,
							changedTouches: [finger],
							bubbles: true,
							cancelable: true
						})
					);
				fire('touchstart', [finger]);
				fire('touchend', []);
			},
			[x, y]
		);
	}

	async lift(): Promise<void> {
		await this.fingers('touchEnd', []);
	}

	async touch(x: number, y: number): Promise<void> {
		await this.press(x, y);
		await this.lift();
		await this.step(30);
	}

	async swipe(points: { x: number; y: number }[]): Promise<void> {
		if (!this.session) throw new Error("la page n'est pas tactile");
		const [start, ...rest] = points;
		await this.session.send('Input.dispatchTouchEvent', {
			type: 'touchStart',
			touchPoints: [start]
		});
		await this.step(3);
		for (const point of rest) {
			await this.session.send('Input.dispatchTouchEvent', {
				type: 'touchMove',
				touchPoints: [point]
			});
			await this.step(2);
		}
		await this.session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
		await this.step(3);
	}

	async close(): Promise<void> {
		await this.page.close();
	}
}

function paeth(left: number, up: number, corner: number) {
	const guess = left + up - corner;
	const toLeft = Math.abs(guess - left);
	const toUp = Math.abs(guess - up);
	const toCorner = Math.abs(guess - corner);
	if (toLeft <= toUp && toLeft <= toCorner) return left;
	return toUp <= toCorner ? up : corner;
}

export function decode(png: Buffer): Picture {
	const chunks: Buffer[] = [];
	let width = 0;
	let height = 0;
	for (let at = 8; at < png.length; ) {
		const length = png.readUInt32BE(at);
		const type = png.toString('ascii', at + 4, at + 8);
		const body = png.subarray(at + 8, at + 8 + length);
		if (type === 'IHDR') {
			width = body.readUInt32BE(0);
			height = body.readUInt32BE(4);
			if (body[8] !== 8 || body[9] !== 6 || body[12] !== 0) {
				throw new Error('image PNG non prise en charge');
			}
		}
		if (type === 'IDAT') chunks.push(body);
		at += length + 12;
	}
	const raw = inflateSync(Buffer.concat(chunks));
	const stride = width * 4;
	const data = Buffer.alloc(stride * height);
	for (let y = 0; y < height; y++) {
		const filter = raw[y * (stride + 1)];
		for (let x = 0; x < stride; x++) {
			const at = y * stride + x;
			const left = x >= 4 ? data[at - 4] : 0;
			const up = y > 0 ? data[at - stride] : 0;
			const corner = x >= 4 && y > 0 ? data[at - stride - 4] : 0;
			const predicted = [0, left, up, (left + up) >> 1, paeth(left, up, corner)][filter];
			data[at] = raw[y * (stride + 1) + 1 + x] + predicted;
		}
	}
	return { width, height, data };
}

function chunk(type: string, body: Buffer) {
	const tagged = Buffer.concat([Buffer.from(type, 'ascii'), body]);
	const frame = Buffer.alloc(tagged.length + 8);
	frame.writeUInt32BE(body.length, 0);
	tagged.copy(frame, 4);
	frame.writeUInt32BE(crc32(tagged), tagged.length + 4);
	return frame;
}

export function encode({ width, height, data }: Picture) {
	const header = Buffer.alloc(13);
	header.writeUInt32BE(width, 0);
	header.writeUInt32BE(height, 4);
	header.set([8, 6, 0, 0, 0], 8);
	const stride = width * 4;
	const raw = Buffer.alloc((stride + 1) * height);
	for (let y = 0; y < height; y++) {
		data.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
	}
	return Buffer.concat([
		Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
		chunk('IHDR', header),
		chunk('IDAT', deflateSync(raw)),
		chunk('IEND', Buffer.alloc(0))
	]);
}

export function differenceBetween(first: Picture, second: Picture): Difference {
	const { width, height } = first;
	const found: Difference = {
		pixels: 0,
		share: 0,
		highest: 0,
		left: width,
		right: 0,
		top: height,
		bottom: 0,
		mask: new Uint8Array(width * height)
	};
	for (let index = 0; index < width * height; index++) {
		let gap = 0;
		for (let channel = index * 4; channel < index * 4 + 4; channel++) {
			gap = Math.max(gap, Math.abs(first.data[channel] - second.data[channel]));
		}
		if (gap === 0) continue;
		const x = index % width;
		const y = Math.floor(index / width);
		found.mask[index] = 1;
		found.pixels += 1;
		found.highest = Math.max(found.highest, gap);
		found.left = Math.min(found.left, x);
		found.right = Math.max(found.right, x);
		found.top = Math.min(found.top, y);
		found.bottom = Math.max(found.bottom, y);
	}
	found.share = found.pixels / (width * height);
	return found;
}
