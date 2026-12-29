import { chromium, type BrowserContext, type Page } from 'playwright';

type Point = readonly [x: number, y: number];
type Answer = 'cancel' | 'hold' | 'device';

type Radio = {
	calls: string[];
	picks: { options: unknown; active: boolean }[];
	answers: Answer[];
	writes: number[][];
	accepted: number[][];
	largest: number;
	seat: number;
	held: (() => void) | null;
	sockets: number;
	notify: (frame: number[]) => void;
	cutLink: () => void;
};

declare global {
	interface Window {
		__radio: Radio;
	}
}

const origin = process.env.E2E_URL ?? 'http://localhost:4173';
const shots = process.env.E2E_SHOTS;

const PLAY_BUTTON: Point = [639, 343];
const ONLINE_BUTTON: Point = [640, 368];
const JOIN_BUTTON: Point = [640, 418];
const PANEL = { x: 436, y: 210, width: 408, height: 300 };

const SERVICE = '5af1d000-7c2e-4b6a-9d3e-2f0c8a51b601';
const SEAT = '5af1d002-7c2e-4b6a-9d3e-2f0c8a51b601';
const UP = '5af1d003-7c2e-4b6a-9d3e-2f0c8a51b601';
const DOWN = '5af1d010-7c2e-4b6a-9d3e-2f0c8a51b601';
const KNOCK = 0;
const REFUSE = 6;
const LINK_STEPS = [
	'connect',
	`service ${SERVICE}`,
	`characteristic ${SEAT}`,
	`read ${SEAT}`,
	`characteristic ${UP}`,
	`characteristic ${DOWN}`,
	`subscribe ${DOWN}`
];
const PATIENCE_MS = 30_000;

const failures: string[] = [];
const errors: string[] = [];

function expect(label: string, ok: boolean, detail: unknown = '') {
	console.log(`${ok ? 'ok' : 'ECHEC'} ${label} ${JSON.stringify(detail)}`);
	if (!ok) failures.push(label);
}

function fakeRadio(present: boolean) {
	const radio = {
		calls: [] as string[],
		picks: [] as { options: unknown; active: boolean }[],
		answers: [] as Answer[],
		writes: [] as number[][],
		accepted: [] as number[][],
		largest: 182,
		seat: 0,
		held: null as (() => void) | null,
		sockets: 0,
		notify: (frame: number[]) => {
			down.value = new DataView(new Uint8Array(frame).buffer);
			down.dispatchEvent(new Event('characteristicvaluechanged'));
		},
		cutLink: () => {
			gatt.connected = false;
			device.dispatchEvent(new Event('gattserverdisconnected'));
		}
	};
	window.__radio = radio;
	const Socket = window.WebSocket;
	window.WebSocket = class extends Socket {
		constructor(url: string | URL, protocols?: string | string[]) {
			super(url, protocols);
			radio.sockets += 1;
		}
	};
	const down = Object.assign(new EventTarget(), {
		value: null as DataView | null,
		startNotifications: async () => {
			radio.calls.push(`subscribe ${down.uuid}`);
			return down;
		},
		uuid: ''
	});
	const characteristic = (uuid: string) => {
		if (uuid.startsWith('5af1d01')) {
			down.uuid = uuid;
			return down;
		}
		return {
			readValue: async () => {
				radio.calls.push(`read ${uuid}`);
				return new DataView(new Uint8Array([radio.seat]).buffer);
			},
			writeValueWithoutResponse: async (value: Uint8Array) => {
				radio.writes.push([...value]);
				if (value.length > radio.largest) throw new DOMException('long', 'NetworkError');
				radio.accepted.push([...value]);
			}
		};
	};
	const gatt = {
		connected: false,
		connect: async () => {
			radio.calls.push('connect');
			gatt.connected = true;
			return {
				getPrimaryService: async (service: string) => {
					radio.calls.push(`service ${service}`);
					return {
						getCharacteristic: async (uuid: string) => {
							radio.calls.push(`characteristic ${uuid}`);
							return characteristic(uuid);
						}
					};
				}
			};
		},
		disconnect: () => {
			radio.calls.push('disconnect');
			gatt.connected = false;
		}
	};
	const device = Object.assign(new EventTarget(), { id: 'essai', gatt });
	const bluetooth = Object.assign(new EventTarget(), {
		getAvailability: async () => true,
		requestDevice: (options: unknown) => {
			radio.picks.push({ options, active: navigator.userActivation.isActive });
			const answer = radio.answers.shift() ?? 'device';
			if (answer === 'cancel') {
				return Promise.reject(new DOMException('cancelled', 'NotFoundError'));
			}
			if (answer === 'hold') {
				return new Promise((resolve) => (radio.held = () => resolve(device)));
			}
			return Promise.resolve(device);
		}
	});
	Object.defineProperty(Navigator.prototype, 'bluetooth', {
		configurable: true,
		get: () => (present ? bluetooth : undefined)
	});
}

async function frames(page: Page, count: number) {
	await page.evaluate(
		(total) =>
			new Promise<void>((resolve) => {
				let seen = 0;
				const step = () => (++seen >= total ? resolve() : requestAnimationFrame(step));
				requestAnimationFrame(step);
			}),
		count
	);
}

async function click(page: Page, [x, y]: Point) {
	await page.mouse.move(x, y);
	await frames(page, 3);
	await page.mouse.down();
	await frames(page, 5);
	await page.mouse.up();
	await Promise.all([frames(page, 20), page.waitForTimeout(500)]);
}

async function escape(page: Page) {
	await page.keyboard.down('Escape');
	await frames(page, 5);
	await page.keyboard.up('Escape');
	await Promise.all([frames(page, 20), page.waitForTimeout(500)]);
}

async function until(label: string, reached: () => Promise<boolean>) {
	const deadline = Date.now() + PATIENCE_MS;
	while (!(await reached())) {
		if (Date.now() > deadline) throw new Error(`jamais atteint : ${label}`);
		await new Promise((resolve) => setTimeout(resolve, 100));
	}
}

const radioOf = <T>(page: Page, read: (radio: Radio) => T) =>
	page.evaluate(`(${read.toString()})(window.__radio)`) as Promise<T>;

async function panel(page: Page, name: string) {
	await page.mouse.move(60, 60);
	await frames(page, 20);
	if (shots) await page.screenshot({ path: `${shots}/${name}.png` });
	return page.screenshot({ clip: PANEL });
}

async function differing(page: Page, first: Buffer, second: Buffer) {
	return page.evaluate(
		async ([one, two]) => {
			const pixels = async (data: string) => {
				const image = new Image();
				image.src = `data:image/png;base64,${data}`;
				await image.decode();
				const canvas = new OffscreenCanvas(image.width, image.height);
				const context = canvas.getContext('2d')!;
				context.drawImage(image, 0, 0);
				return context.getImageData(0, 0, image.width, image.height).data;
			};
			const [before, after] = [await pixels(one), await pixels(two)];
			let count = 0;
			for (let index = 0; index < before.length; index += 4) {
				if (Math.abs(before[index] - after[index]) > 24) count += 1;
			}
			return count;
		},
		[first.toString('base64'), second.toString('base64')] as const
	);
}

const browser = await chromium.launch({
	executablePath: process.env.CHROMIUM_PATH || undefined,
	args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader']
});

async function offlinePlayMenu(present: boolean): Promise<{ context: BrowserContext; page: Page }> {
	const context = await browser.newContext({
		locale: 'fr-FR',
		viewport: { width: 1280, height: 720 },
		serviceWorkers: 'block'
	});
	const page = await context.newPage();
	page.on('pageerror', (error) => errors.push(error.message));
	page.on('console', (message) => {
		const icon = message.location().url.endsWith('/favicon.ico');
		if (message.type() === 'error' && !icon) errors.push(message.text());
	});
	await page.addInitScript(fakeRadio, present);
	await page.goto(`${origin}/`);
	await page.goto(`${origin}/play`);
	await page.waitForSelector('canvas#canvas');
	await page.waitForFunction(() => document.querySelector('progress') === null, null, {
		timeout: 60000
	});
	await context.setOffline(true);
	await page.waitForTimeout(6000);
	await click(page, PLAY_BUTTON);
	await page.waitForTimeout(3000);
	return { context, page };
}

const without = await offlinePlayMenu(false);
const hidden = await panel(without.page, 'sans-bluetooth');
await without.context.close();

const { context, page } = await offlinePlayMenu(true);
const offered = await panel(page, 'avec-bluetooth');
const gap = await differing(page, hidden, offered);
expect('bouton En ligne seulement avec Web Bluetooth', gap > 2000, gap);
await click(page, ONLINE_BUTTON);
const menu = await panel(page, 'menu-bluetooth');

await page.evaluate(() => (window.__radio.answers = ['cancel']));
await click(page, JOIN_BUTTON);
const cancelled = await radioOf(page, (radio) => ({ picks: radio.picks, calls: radio.calls }));
expect('abandon : une demande, aucune connexion', cancelled.picks.length === 1, cancelled);
expect('abandon : rien ne se connecte', cancelled.calls.length === 0, cancelled.calls);
const stayed = await differing(page, menu, await panel(page, 'apres-abandon'));
expect('abandon : on reste sur le menu sans erreur', stayed < 2000, stayed);
expect(
	'filtre du service',
	JSON.stringify(cancelled.picks[0]?.options) ===
		JSON.stringify({ filters: [{ services: [SERVICE] }] }),
	cancelled.picks[0]?.options
);
expect('activation utilisateur au moment de la demande', cancelled.picks[0]?.active === true);

await page.evaluate(() => (window.__radio.answers = ['hold']));
await click(page, JOIN_BUTTON);
await context.setOffline(false);
await page.waitForTimeout(1000);
await click(page, JOIN_BUTTON);
expect(
	'un second appui ne relance pas la fenêtre',
	(await radioOf(page, (radio) => radio.picks.length)) === 2
);
const frozen = await differing(page, menu, await panel(page, 'internet-revenu'));
expect('accès figé pendant le choix', frozen < 2000, frozen);
await context.setOffline(true);
await page.waitForTimeout(6000);
await escape(page);
await page.waitForTimeout(3000);
await page.evaluate(() => window.__radio.held?.());
await page.waitForTimeout(1500);
expect(
	'quitter le menu oublie le choix en cours',
	(await radioOf(page, (radio) => radio.calls.length)) === 0
);
await click(page, ONLINE_BUTTON);

await click(page, JOIN_BUTTON);
await until('abonnement', async () =>
	(await radioOf(page, (radio) => radio.calls)).some((call) => call.startsWith('subscribe'))
);
const steps = await radioOf(page, (radio) => radio.calls);
expect(
	'connexion, place, abonnement',
	JSON.stringify(steps) === JSON.stringify(LINK_STEPS),
	steps
);
await until('trame acceptée', async () => (await radioOf(page, (radio) => radio.accepted)).length > 0);
const sent = await radioOf(page, (radio) => ({ writes: radio.writes, accepted: radio.accepted }));
const sizes = sent.writes.map((frame) => frame.length);
expect('premier Knock de 512 octets', sizes[0] === 512 && sent.writes[0][0] === KNOCK, sizes[0]);
expect(
	'descente jusqu à la taille acceptée',
	JSON.stringify(sizes.slice(0, 5)) === JSON.stringify([512, 512, 244, 244, 182]),
	sizes
);
const lobby = await panel(page, 'salon');
await page.evaluate((refuse) => window.__radio.notify([refuse]), REFUSE);
await until('déconnexion', async () =>
	(await radioOf(page, (radio) => radio.calls)).includes('disconnect')
);
await frames(page, 45);
const refused = await panel(page, 'erreur-refus');
expect('réponse Refuse : écran d erreur', (await differing(page, lobby, refused)) > 2000);

await escape(page);
await page.evaluate(() => {
	window.__radio.calls.length = 0;
	window.__radio.seat = 255;
});
await click(page, JOIN_BUTTON);
await until('salon plein', async () =>
	(await radioOf(page, (radio) => radio.calls)).includes('disconnect')
);
const full = await radioOf(page, (radio) => radio.calls);
expect(
	'place 255 : pas d abonnement',
	!full.some((call) => call.startsWith('subscribe')),
	full
);
await frames(page, 45);
await panel(page, 'erreur-plein');

await escape(page);
await page.evaluate(() => {
	window.__radio.calls.length = 0;
	window.__radio.accepted.length = 0;
	window.__radio.seat = 0;
});
await click(page, JOIN_BUTTON);
await until('nouvel abonnement', async () =>
	(await radioOf(page, (radio) => radio.accepted)).length > 0
);
const second = await panel(page, 'second-salon');
await page.evaluate(() => window.__radio.cutLink());
await frames(page, 60);
const lost = await differing(page, second, await panel(page, 'liaison-perdue'));
expect('liaison coupée : écran d erreur', lost > 2000, lost);

await escape(page);
await click(page, JOIN_BUTTON);
await page.waitForTimeout(1000);
const kept = await page.evaluate(() => ({
	resume: sessionStorage.getItem('sandfight.resume'),
	sockets: window.__radio.sockets
}));
expect('aucune reprise ni signalisation par internet', !kept.resume && kept.sockets === 0, kept);
await context.setOffline(false);
await page.goBack();
await page.waitForTimeout(1500);
const left = await page.evaluate(() => sessionStorage.getItem('sandfight.resume'));
expect('retour arrière : rien à reprendre', left === null, left);

expect('aucune erreur dans la console', errors.length === 0, errors);
await context.close();
await browser.close();
if (failures.length > 0) {
	console.error(failures.join('\n'));
	process.exit(1);
}
console.log('ok');
