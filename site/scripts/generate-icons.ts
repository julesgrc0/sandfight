import { deflateSync } from 'node:zlib';
import { join, resolve } from 'node:path';

const staticDir = join(resolve(import.meta.dirname, '..'), 'static');

const BACKGROUND = [0x16, 0x12, 0x1c];
const SAND = [0xff, 0xd2, 0x3f];
const ORANGE = [0xff, 0x8a, 0x1f];

type Rgb = number[];

const rectangles: { x: number; y: number; width: number; height: number; color: Rgb }[] = [
	{ x: 2, y: 10, width: 12, height: 4, color: SAND },
	{ x: 4, y: 8, width: 8, height: 2, color: SAND },
	{ x: 6, y: 6, width: 4, height: 2, color: ORANGE }
];

const source = (x: number, y: number): Rgb =>
	rectangles.find(
		(r) => x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height
	)?.color ?? BACKGROUND;

const crcTable = Array.from({ length: 256 }, (_, n) => {
	let c = n;
	for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
	return c >>> 0;
});

function crc32(bytes: Uint8Array): number {
	let c = 0xffffffff;
	for (const byte of bytes) c = crcTable[(c ^ byte) & 255] ^ (c >>> 8);
	return (c ^ 0xffffffff) >>> 0;
}

function chunk(type: string, data: Uint8Array): Uint8Array {
	const out = new Uint8Array(12 + data.length);
	const view = new DataView(out.buffer);
	view.setUint32(0, data.length);
	out.set(new TextEncoder().encode(type), 4);
	out.set(data, 8);
	view.setUint32(8 + data.length, crc32(out.subarray(4, 8 + data.length)));
	return out;
}

function png(size: number, scale: number): Uint8Array {
	const offset = Math.floor((size - 16 * scale) / 2);
	const rows = new Uint8Array(size * (size * 3 + 1));
	for (let y = 0; y < size; y++) {
		const row = y * (size * 3 + 1);
		for (let x = 0; x < size; x++) {
			const inside = x >= offset && y >= offset && x < offset + 16 * scale && y < offset + 16 * scale;
			const color = inside
				? source(Math.floor((x - offset) / scale), Math.floor((y - offset) / scale))
				: BACKGROUND;
			rows.set(color, row + 1 + x * 3);
		}
	}
	const header = new Uint8Array(13);
	const view = new DataView(header.buffer);
	view.setUint32(0, size);
	view.setUint32(4, size);
	header.set([8, 2, 0, 0, 0], 8);
	const parts = [
		new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]),
		chunk('IHDR', header),
		chunk('IDAT', deflateSync(rows)),
		chunk('IEND', new Uint8Array())
	];
	return Uint8Array.from(parts.flatMap((part) => Array.from(part)));
}

function ico(image: Uint8Array, size: number): Uint8Array {
	const header = new Uint8Array(22);
	const view = new DataView(header.buffer);
	view.setUint16(2, 1, true);
	view.setUint16(4, 1, true);
	header[6] = size;
	header[7] = size;
	view.setUint16(10, 1, true);
	view.setUint16(12, 24, true);
	view.setUint32(14, image.length, true);
	view.setUint32(18, 22, true);
	return Uint8Array.from([...header, ...image]);
}

const files: [string, Uint8Array][] = [
	['favicon.ico', ico(png(32, 2), 32)],
	['favicon-32.png', png(32, 2)],
	['apple-touch-icon.png', png(180, 10)],
	['icon-192.png', png(192, 12)],
	['icon-512.png', png(512, 32)]
];

for (const [name, bytes] of files) await Bun.write(join(staticDir, name), bytes);
