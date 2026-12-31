import type { Picture } from './game-frames';

const GAP = 4;
const LABEL_SCALE = 3;
const LABEL_PADDING = 3;
const DIGITS = [
	'111101101101111',
	'010110010010111',
	'111001111100111',
	'111001111001111',
	'101101111001001',
	'111100111001111',
	'111100111101111',
	'111001001001001',
	'111101111101111',
	'111101111001111'
];

export function blank(width: number, height: number): Picture {
	const data = Buffer.alloc(width * height * 4);
	for (let at = 3; at < data.length; at += 4) data[at] = 255;
	return { width, height, data };
}

export function paste(target: Picture, source: Picture, left: number, top: number) {
	for (let y = 0; y < source.height && top + y < target.height; y++) {
		const row = y * source.width * 4;
		const width = Math.min(source.width, target.width - left);
		source.data.copy(target.data, ((top + y) * target.width + left) * 4, row, row + width * 4);
	}
}

export function label(text: string): Picture {
	const digits = [...text].filter((letter) => letter >= '0' && letter <= '9');
	const width = digits.length * 4 * LABEL_SCALE + 2 * LABEL_PADDING;
	const out = blank(width, 5 * LABEL_SCALE + 2 * LABEL_PADDING);
	digits.forEach((digit, place) => {
		[...DIGITS[Number(digit)]].forEach((dot, index) => {
			if (dot !== '1') return;
			const mark = blank(LABEL_SCALE, LABEL_SCALE);
			mark.data.fill(255);
			paste(
				out,
				mark,
				LABEL_PADDING + (place * 4 + (index % 3)) * LABEL_SCALE,
				LABEL_PADDING + Math.floor(index / 3) * LABEL_SCALE
			);
		});
	});
	return out;
}

export function sheet(tiles: Picture[], most: number): Picture {
	const width = Math.max(...tiles.map((picture) => picture.width));
	const height = Math.max(...tiles.map((picture) => picture.height));
	const columns = Math.min(most, tiles.length);
	const rows = Math.ceil(tiles.length / columns);
	const out = blank(columns * (width + GAP) - GAP, rows * (height + GAP) - GAP);
	tiles.forEach((picture, index) => {
		const left = (index % columns) * (width + GAP);
		paste(out, picture, left, Math.floor(index / columns) * (height + GAP));
	});
	return out;
}
