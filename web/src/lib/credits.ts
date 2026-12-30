import type { Messages } from './i18n/messages/fr.ts';

export type Credit = {
	name: string;
	license: string;
	use: keyof Messages['credits']['use'];
	url: string;
	packages?: string[];
};

export type CreditSection = {
	id: keyof Messages['credits']['sections'];
	entries: Credit[];
};

export const creditSections: CreditSection[] = [
	{
		id: 'police',
		entries: [
			{
				name: 'Pixelify Sans',
				license: 'OFL-1.1',
				use: 'pixelify',
				url: 'https://github.com/eifetx/Pixelify-Sans',
				packages: ['@fontsource/pixelify-sans']
			}
		]
	},
	{
		id: 'icones',
		entries: [
			{
				name: 'Lucide',
				license: 'ISC',
				use: 'lucide',
				url: 'https://lucide.dev',
				packages: ['@lucide/svelte']
			},
			{
				name: 'Feather',
				license: 'MIT',
				use: 'feather',
				url: 'https://feathericons.com'
			}
		]
	},
	{
		id: 'moteur',
		entries: [
			{
				name: 'raylib (C)',
				license: 'Zlib',
				use: 'raylib',
				url: 'https://www.raylib.com'
			},
			{
				name: 'Emscripten',
				license: 'MIT',
				use: 'emscripten',
				url: 'https://emscripten.org'
			},
			{
				name: 'Rust',
				license: 'MIT OR Apache-2.0',
				use: 'rust',
				url: 'https://www.rust-lang.org'
			},
			{
				name: 'Kotlin',
				license: 'Apache-2.0',
				use: 'kotlin',
				url: 'https://kotlinlang.org'
			},
			{
				name: 'SDL3',
				license: 'Zlib',
				use: 'sdl3',
				url: 'https://libsdl.org'
			}
		]
	},
	{
		id: 'rust',
		entries: [
		{ name: 'bluest', license: 'BSD-2-Clause OR Apache-2.0', use: 'bluest', url: 'https://github.com/alexmoon/bluest' },
		{ name: 'bluer', license: 'BSD-2-Clause', use: 'bluer', url: 'https://github.com/bluez/bluer' },
		{ name: 'dbus', license: 'Apache-2.0 OR MIT', use: 'dbus', url: 'https://github.com/diwic/dbus-rs' },
		{ name: 'windows', license: 'MIT OR Apache-2.0', use: 'windows', url: 'https://github.com/microsoft/windows-rs' },
		{ name: 'objc2-core-bluetooth', license: 'Zlib OR Apache-2.0 OR MIT', use: 'coreBluetooth', url: 'https://crates.io/crates/objc2-core-bluetooth' },
		{ name: 'dispatch2', license: 'Zlib OR Apache-2.0 OR MIT', use: 'dispatch', url: 'https://crates.io/crates/dispatch2' },
		{ name: 'jni', license: 'MIT OR Apache-2.0', use: 'jni', url: 'https://github.com/jni-rs/jni-rs' },
		{ name: 'raylib-rs', license: 'Zlib', use: 'raylibRs', url: 'https://github.com/raylib-rs/raylib-rs', packages: ['raylib', 'raylib-sys'] },
		{ name: 'sdl3-sys', license: 'Zlib', use: 'sdl3Sys', url: 'https://codeberg.org/maia/sdl3-sys-rs' },
		{ name: 'serde', license: 'MIT OR Apache-2.0', use: 'serde', url: 'https://serde.rs' },
		{ name: 'serde_json', license: 'MIT OR Apache-2.0', use: 'serdeJson', url: 'https://crates.io/crates/serde_json' },
		{ name: 'postcard', license: 'MIT OR Apache-2.0', use: 'postcard', url: 'https://crates.io/crates/postcard' },
		{ name: 'lz4_flex', license: 'MIT', use: 'lz4', url: 'https://crates.io/crates/lz4_flex' },
		{ name: 'libm', license: 'MIT', use: 'libm', url: 'https://github.com/rust-lang/compiler-builtins' },
		{ name: 'thiserror', license: 'MIT OR Apache-2.0', use: 'thiserror', url: 'https://crates.io/crates/thiserror' },
		{ name: 'log', license: 'MIT OR Apache-2.0', use: 'log', url: 'https://crates.io/crates/log' },
		{ name: 'env_logger', license: 'MIT OR Apache-2.0', use: 'envLogger', url: 'https://crates.io/crates/env_logger' },
		{ name: 'bitflags', license: 'MIT OR Apache-2.0', use: 'bitflags', url: 'https://crates.io/crates/bitflags' },
		{ name: 'tokio', license: 'MIT', use: 'tokio', url: 'https://crates.io/crates/tokio' },
		{ name: 'tokio-tungstenite', license: 'MIT', use: 'tungstenite', url: 'https://crates.io/crates/tokio-tungstenite' },
		{ name: 'futures-util', license: 'MIT OR Apache-2.0', use: 'futures', url: 'https://crates.io/crates/futures-util' },
		{ name: 'webrtc', license: 'MIT OR Apache-2.0', use: 'webrtc', url: 'https://webrtc.rs' },
		{ name: 'bytes', license: 'MIT', use: 'bytes', url: 'https://crates.io/crates/bytes' },
		{ name: 'async-trait', license: 'MIT OR Apache-2.0', use: 'asyncTrait', url: 'https://crates.io/crates/async-trait' },
		{ name: 'crossbeam-channel', license: 'MIT OR Apache-2.0', use: 'crossbeam', url: 'https://crates.io/crates/crossbeam-channel' },
		{ name: 'anyhow', license: 'MIT OR Apache-2.0', use: 'anyhow', url: 'https://crates.io/crates/anyhow' },
		{ name: 'winreg', license: 'MIT', use: 'winreg', url: 'https://crates.io/crates/winreg' },
		{ name: 'objc2', license: 'MIT', use: 'objc2', url: 'https://crates.io/crates/objc2' },
		{ name: 'objc2-foundation', license: 'MIT', use: 'foundation', url: 'https://crates.io/crates/objc2-foundation' },
		{ name: 'png', license: 'MIT OR Apache-2.0', use: 'png', url: 'https://crates.io/crates/png' },
		{ name: 'resvg', license: 'Apache-2.0 OR MIT', use: 'resvg', url: 'https://crates.io/crates/resvg' },
		{ name: 'flate2', license: 'MIT OR Apache-2.0', use: 'flate2', url: 'https://crates.io/crates/flate2' },
		{ name: 'object', license: 'Apache-2.0 OR MIT', use: 'object', url: 'https://crates.io/crates/object' },
		{ name: 'rustix', license: 'Apache-2.0 OR MIT', use: 'rustix', url: 'https://crates.io/crates/rustix' },
		{ name: 'ed25519-dalek', license: 'BSD-3-Clause', use: 'signatures', url: 'https://github.com/dalek-cryptography/curve25519-dalek' },
		{ name: 'sha2', license: 'MIT OR Apache-2.0', use: 'sha2', url: 'https://crates.io/crates/sha2' },
		{ name: 'getrandom', license: 'MIT OR Apache-2.0', use: 'getrandom', url: 'https://crates.io/crates/getrandom' },
		{ name: 'proptest', license: 'MIT OR Apache-2.0', use: 'proptest', url: 'https://crates.io/crates/proptest' },
		{ name: 'criterion', license: 'Apache-2.0 OR MIT', use: 'criterion', url: 'https://crates.io/crates/criterion' }
		]
	},
	{
		id: 'web',
		entries: [
		{ name: '@sveltejs/kit', license: 'MIT', use: 'kit', url: 'https://svelte.dev/docs/kit' },
		{ name: '@sveltejs/adapter-static', license: 'MIT', use: 'adapter', url: 'https://svelte.dev/docs/kit/adapter-static' },
		{ name: '@sveltejs/vite-plugin-svelte', license: 'MIT', use: 'vitePlugin', url: 'https://github.com/sveltejs/vite-plugin-svelte' },
		{ name: 'svelte', license: 'MIT', use: 'svelte', url: 'https://svelte.dev' },
		{ name: 'svelte-check', license: 'MIT', use: 'svelteCheck', url: 'https://github.com/sveltejs/language-tools' },
		{ name: 'Tailwind CSS', license: 'MIT', use: 'tailwind', url: 'https://tailwindcss.com', packages: ['tailwindcss', '@tailwindcss/vite'] },
		{ name: 'daisyui', license: 'MIT', use: 'daisyui', url: 'https://daisyui.com' },
		{ name: 'vite', license: 'MIT', use: 'vite', url: 'https://vite.dev' },
		{ name: 'vitest', license: 'MIT', use: 'vitest', url: 'https://vitest.dev' },
		{ name: 'typescript', license: 'Apache-2.0', use: 'typescript', url: 'https://www.typescriptlang.org' },
		{ name: 'playwright', license: 'Apache-2.0', use: 'playwright', url: 'https://playwright.dev' },
		{ name: '@types/node', license: 'MIT', use: 'nodeTypes', url: 'https://github.com/DefinitelyTyped/DefinitelyTyped' }
		]
	},
	{
		id: 'original',
		entries: []
	}
];

export const creditedPackages = (): string[] =>
	creditSections.flatMap((section) =>
		section.entries.flatMap((entry) => [entry.name, ...(entry.packages ?? [])])
	);
