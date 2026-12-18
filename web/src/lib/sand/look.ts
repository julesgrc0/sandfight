import type { ThemeName } from '../season';

export type TreeKind = 'round' | 'pine' | 'bare';
export type ParticleKind = 'snow' | 'leaf' | 'petal' | 'confetti' | 'heart' | 'bat' | 'spark';
export type Garland = 'lights' | 'bunting';

export type HeroLook = {
	grains: readonly [string, string, string, string];
	rock: string;
	tree: TreeKind;
	trunk: string;
	foliage: readonly [string, string];
	snow: boolean;
	flowers: readonly string[];
	sun: string | undefined;
	moon: string | undefined;
	stars: boolean;
	eggs: readonly string[];
	pumpkins: boolean;
	garland: Garland | undefined;
	garlandColors: readonly string[];
	particle: ParticleKind;
	particleColors: readonly string[];
	density: number;
};

const WOOD = '#7a502e';
const SNOW = '#fafcff';
const GOLD = '#ffd23f';
const RED = '#e8453c';

const base: HeroLook = {
	grains: ['#ffd23f', '#ff8a1f', '#e8b04a', '#c98a2b'],
	rock: '#3d3647',
	tree: 'round',
	trunk: WOOD,
	foliage: ['#469640', '#54a64a'],
	snow: false,
	flowers: [],
	sun: undefined,
	moon: undefined,
	stars: false,
	eggs: [],
	pumpkins: false,
	garland: undefined,
	garlandColors: [],
	particle: 'snow',
	particleColors: [SNOW],
	density: 0
};

const looks: Record<ThemeName, HeroLook> = {
	printemps: {
		...base,
		rock: '#3a4a2c',
		flowers: ['#ffa0d0', GOLD, '#fffaf0'],
		particle: 'petal',
		particleColors: ['#ffa0d0', '#fffaf0'],
		density: 40
	},
	ete: {
		...base,
		grains: ['#ecc474', '#f6d082', '#e0b868', '#fcda90'],
		rock: '#5a4a30',
		foliage: ['#22682c', '#2a7634'],
		sun: GOLD,
		flowers: [GOLD],
		particle: 'spark',
		particleColors: ['#fff2a0', '#ffe070'],
		density: 18
	},
	automne: {
		...base,
		grains: ['#e88030', '#d0502a', '#f0b040', '#c85a30'],
		rock: '#4a3424',
		foliage: ['#e88030', '#d0502a'],
		particle: 'leaf',
		particleColors: ['#e88030', '#d0502a', '#f0b040'],
		density: 36
	},
	hiver: {
		...base,
		grains: [SNOW, '#e6eef6', '#cfdcea', '#aad6e2'],
		rock: '#6f8aa0',
		tree: 'pine',
		foliage: ['#245840', '#2c6448'],
		snow: true,
		particle: 'snow',
		particleColors: [SNOW, '#e6eef6'],
		density: 70
	},
	noel: {
		...base,
		grains: [SNOW, '#cfdcea', '#e0381f', GOLD],
		rock: '#6f8aa0',
		tree: 'pine',
		foliage: ['#245840', '#2c6448'],
		snow: true,
		garland: 'lights',
		garlandColors: [RED, GOLD, '#3a9a5a', '#7fd0e8'],
		particle: 'snow',
		particleColors: [SNOW, '#e6eef6'],
		density: 80
	},
	'nouvel-an': {
		...base,
		grains: [GOLD, '#fffaf0', '#c8c8e0', '#a090d8'],
		rock: '#2a3262',
		tree: 'pine',
		foliage: ['#1c3a48', '#244858'],
		snow: true,
		stars: true,
		particle: 'confetti',
		particleColors: [GOLD, '#fffaf0', '#c8c8e0', '#a090d8'],
		density: 50
	},
	halloween: {
		...base,
		grains: ['#ff8a1f', '#e07a3a', '#b070e0', '#9a8aa8'],
		rock: '#4a3a5c',
		tree: 'bare',
		trunk: '#2a1c36',
		moon: '#f0a040',
		pumpkins: true,
		particle: 'bat',
		particleColors: ['#9a6ad0', '#e07a3a'],
		density: 14
	},
	paques: {
		...base,
		grains: ['#ffa0d0', '#7fd0e8', GOLD, '#b8e8a0'],
		rock: '#3a5a40',
		foliage: ['#60ba40', '#7cd456'],
		flowers: ['#ffa0d0', '#7fd0e8', GOLD, '#fffaf0'],
		eggs: ['#ffa0d0', '#7fd0e8', GOLD, '#b070e0'],
		particle: 'petal',
		particleColors: ['#ffa0d0', GOLD],
		density: 30
	},
	'fete-nationale': {
		...base,
		grains: ['#3a9ad0', '#fffaf0', RED, GOLD],
		rock: '#2a4068',
		foliage: ['#2a7634', '#34883e'],
		garland: 'bunting',
		garlandColors: ['#3a9ad0', '#fffaf0', RED],
		particle: 'confetti',
		particleColors: ['#3a9ad0', '#fffaf0', RED],
		density: 50
	},
	'saint-valentin': {
		...base,
		grains: ['#ffa0d0', RED, '#f0b8cc', '#fffaf0'],
		rock: '#4c2a3e',
		foliage: ['#e0709c', '#f0a0bc'],
		flowers: ['#e8453c', '#ffa0d0'],
		particle: 'heart',
		particleColors: [RED, '#ffa0d0', '#f0b8cc'],
		density: 24
	}
};

export const heroLook = (name: ThemeName): HeroLook => looks[name];
