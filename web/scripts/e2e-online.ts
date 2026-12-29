import { chromium, type Page, type WebSocketRoute } from 'playwright';

type Lane = {
	ordered: boolean;
	retransmits: number | null;
	sent: number[][];
	received: number[][];
};
type Point = readonly [x: number, y: number];

declare global {
	interface Window {
		__lanes: Record<number, Lane>;
		__held: boolean;
	}
}

const origin = process.env.E2E_URL ?? 'http://localhost:4173';

const RELIABLE = 0;
const FAST = 1;
const REPORT = 7;
const PLAYED_FIELD = 3;

const PLAY_BUTTON: Point = [639, 343];
const ONLINE_BUTTON: Point = [640, 368];
const HOST_BUTTON: Point = [640, 342];
const LAUNCH_BUTTON: Point = [1184, 34];

const PATIENCE_MS = 30_000;
const WARM_STEPS = 60;
const WATCHED_STEPS = 300;
const PAUSE_MS = 3_000;
const STEPS_AFTER_PAUSE = 120;
const LARGEST_GAP = 60;
const LARGEST_MESSAGE = 1024;
const LARGEST_RATE = 25;

const failures: string[] = [];

function expect(label: string, ok: boolean, detail: unknown = '') {
	console.log(`${ok ? 'ok' : 'ECHEC'} ${label} ${JSON.stringify(detail)}`);
	if (!ok) failures.push(label);
}

const seats = new Map<string, WebSocketRoute>();

function takeSeat(socket: WebSocketRoute) {
	const id = new URL(socket.url()).searchParams.get('id') ?? '';
	seats.set(id, socket);
	socket.onClose(() => seats.delete(id));
	socket.onMessage((text) => {
		const frame = JSON.parse(String(text)) as { dst?: string };
		if (!frame.dst) return;
		const target = seats.get(frame.dst);
		if (target) target.send(JSON.stringify({ ...frame, src: id }));
		else socket.send(JSON.stringify({ type: 'EXPIRE', dst: id, src: frame.dst }));
	});
	socket.send(JSON.stringify({ type: 'OPEN' }));
}

function observe() {
	const lanes: Record<number, Lane> = {};
	window.__lanes = lanes;
	window.__held = false;
	const create = RTCPeerConnection.prototype.createDataChannel;
	RTCPeerConnection.prototype.createDataChannel = function (label, options) {
		const channel = create.call(this, label, options);
		const lane: Lane = {
			ordered: channel.ordered,
			retransmits: channel.maxRetransmits,
			sent: [],
			received: []
		};
		lanes[options?.id ?? -1] = lane;
		channel.addEventListener('message', (event: MessageEvent<ArrayBuffer>) => {
			lane.received.push([...new Uint8Array(event.data)]);
		});
		const send = channel.send.bind(channel) as (data: Uint8Array<ArrayBuffer>) => void;
		channel.send = (data: unknown) => {
			const bytes = data as Uint8Array<ArrayBuffer>;
			lane.sent.push([...bytes]);
			send(bytes);
		};
		return channel;
	};
	const request = window.requestAnimationFrame.bind(window);
	window.requestAnimationFrame = (callback) =>
		request(function release(time) {
			if (window.__held) request(release);
			else callback(time);
		});
}

function playedSteps(lane: Lane | undefined): number {
	const report = lane?.received.findLast((message) => message[0] === REPORT);
	if (!report) return 0;
	let at = 0;
	let value = 0;
	for (let field = 0; field <= PLAYED_FIELD; field += 1) {
		value = 0;
		let scale = 1;
		let byte: number;
		do {
			byte = report[at++];
			value += (byte & 127) * scale;
			scale *= 128;
		} while (byte >= 128);
	}
	return value;
}

const browser = await chromium.launch({
	executablePath: process.env.CHROMIUM_PATH || undefined,
	args: [
		'--use-gl=angle',
		'--use-angle=swiftshader',
		'--enable-unsafe-swiftshader',
		'--disable-features=WebRtcHideLocalIpsWithMdns'
	]
});

async function frames(page: Page, count: number) {
	await page.evaluate(
		(wanted) =>
			new Promise<void>((resolve) => {
				let left = wanted;
				const next = () => (left-- > 0 ? requestAnimationFrame(next) : resolve());
				next();
			}),
		count
	);
}

async function open(name: string, hash: string): Promise<Page> {
	const context = await browser.newContext({ locale: 'fr-FR', viewport: { width: 1280, height: 720 } });
	await context.routeWebSocket((url) => url.pathname.endsWith('/peerjs'), takeSeat);
	const page = await context.newPage();
	page.on('pageerror', (error) => failures.push(`${name} : ${error.message}`));
	page.on('console', (line) => {
		if (line.type() === 'error') failures.push(`${name} : ${line.text()}`);
	});
	await page.addInitScript(observe);
	await page.goto(`${origin}/play?theme=ete${hash}`);
	await page.waitForFunction(() => document.querySelector('progress') === null, null, {
		timeout: PATIENCE_MS
	});
	await Promise.all([frames(page, 60), page.waitForTimeout(1000)]);
	return page;
}

async function click(page: Page, [x, y]: Point) {
	await page.mouse.move(x, y);
	await frames(page, 3);
	await page.mouse.down();
	await frames(page, 5);
	await page.mouse.up();
	await Promise.all([frames(page, 45), page.waitForTimeout(750)]);
}

const lanesOf = (page: Page) => page.evaluate(() => window.__lanes);

async function until(label: string, reached: () => boolean | Promise<boolean>) {
	const deadline = Date.now() + PATIENCE_MS;
	while (!(await reached())) {
		if (Date.now() > deadline) throw new Error(`${label} : rien après ${PATIENCE_MS / 1000} s`);
		await new Promise((resolve) => setTimeout(resolve, 100));
	}
	console.log(`ok ${label}`);
}

async function play() {
	const host = await open('hôte', '');
	for (const button of [PLAY_BUTTON, ONLINE_BUTTON, HOST_BUTTON]) await click(host, button);
	await until('le salon est ouvert', () => seats.size > 0);
	const code = [...seats.keys()][0].split('-').at(-1);
	const guest = await open('invité', `#join=${code}`);
	const pages = [host, guest];
	const states = () => Promise.all(pages.map(lanesOf));
	const steps = async () => (await states()).map((lanes) => playedSteps(lanes[FAST])).reverse();
	const reliable = async () =>
		(await states()).map((lanes) => lanes[RELIABLE].sent.length + lanes[RELIABLE].received.length);

	await until(
		"l'invité est dans le salon",
		async () => ((await lanesOf(guest))[RELIABLE]?.received.length ?? 0) > 1
	);
	await click(host, LAUNCH_BUTTON);
	await until(
		'la partie avance des deux côtés',
		async () => Math.min(...(await steps())) >= WARM_STEPS
	);

	const opening = await reliable();
	const started = performance.now();
	const before = (await states()).map((lanes) => lanes[FAST].sent.length);
	await until('cinq secondes de jeu', async () => Math.min(...(await steps())) >= WATCHED_STEPS);
	const seconds = (performance.now() - started) / 1000;
	const lanes = await states();
	const rates = lanes.map((lane, index) => (lane[FAST].sent.length - before[index]) / seconds);
	const reached = await steps();
	const sizes = lanes.flatMap((lane) =>
		[RELIABLE, FAST].flatMap((id) => lane[id].sent.map((message) => message.length))
	);

	for (const [index, name] of ['hôte', 'invité'].entries()) {
		const { [RELIABLE]: safe, [FAST]: fast } = lanes[index];
		expect(`${name} : canal fiable`, safe.ordered && safe.retransmits === null);
		expect(`${name} : canal rapide`, !fast.ordered && fast.retransmits === 0);
	}
	expect(
		'au plus une seconde entre les deux',
		Math.abs(reached[0] - reached[1]) <= LARGEST_GAP,
		reached
	);
	expect(
		`au plus ${LARGEST_RATE} messages par seconde`,
		Math.max(...rates) <= LARGEST_RATE,
		rates.map((rate) => Number(rate.toFixed(1)))
	);
	expect(
		`au plus ${LARGEST_MESSAGE} octets par message`,
		Math.max(...sizes) <= LARGEST_MESSAGE,
		Math.max(...sizes)
	);

	await host.evaluate(() => (window.__held = true));
	await host.waitForTimeout(PAUSE_MS);
	const paused = await steps();
	await host.evaluate(() => (window.__held = false));
	await until(
		"la partie repart après trois secondes d'arrêt de l'hôte",
		async () => Math.min(...(await steps())) >= Math.max(...paused) + STEPS_AFTER_PAUSE
	);
	const closing = await reliable();
	expect('rien sur le canal fiable pendant la partie', closing.join() === opening.join(), {
		opening,
		closing
	});
}

try {
	await play();
} catch (error) {
	failures.push(error instanceof Error ? error.message : String(error));
}
await browser.close();
if (failures.length > 0) {
	console.error(failures.join('\n'));
	process.exit(1);
}
console.log('ok');
