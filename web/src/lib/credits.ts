export type Credit = {
	name: string;
	license: string;
	description: string;
	url: string;
	packages?: string[];
};

export type CreditSection = {
	id: string;
	title: string;
	intro: string;
	entries: Credit[];
};

export const creditSections: CreditSection[] = [
	{
		id: 'police',
		title: 'Police',
		intro:
			'Le site utilise la police Pixelify Sans. Copyright 2021 The Pixelify Sans Project Authors, licence SIL Open Font License 1.1.',
		entries: [
			{
				name: 'Pixelify Sans',
				license: 'OFL-1.1',
				description: 'Police pixel du site, paquet @fontsource/pixelify-sans',
				url: 'https://github.com/eifetx/Pixelify-Sans',
				packages: ['@fontsource/pixelify-sans']
			}
		]
	},
	{
		id: 'icones',
		title: 'Icônes',
		intro:
			'Les icônes du jeu et du site viennent de Lucide (lucide-static 1.91.0, copyright 2026 Lucide Icons and Contributors). Certaines dérivent de Feather et relèvent aussi de sa licence MIT (copyright 2013-present Cole Bemis). Les SVG d\'origine et le texte des licences sont dans crates/sf-assets/vendor/lucide/.',
		entries: [
			{
				name: 'Lucide',
				license: 'ISC',
				description: 'Icônes d\'interface du jeu et du site, paquet @lucide/svelte',
				url: 'https://lucide.dev',
				packages: ['@lucide/svelte']
			},
			{
				name: 'Feather',
				license: 'MIT',
				description:
					'Origine des icônes arrow-left, check, chevrons, info, link, lock, log-out, maximize, minus, plus, server, trash-2, triangle-alert et x',
				url: 'https://feathericons.com'
			}
		]
	},
	{
		id: 'moteur',
		title: 'Moteur et chaîne de compilation',
		intro: 'Le jeu est écrit en Rust et dessiné avec raylib, en natif comme dans le navigateur.',
		entries: [
			{
				name: 'raylib (C)',
				license: 'Zlib',
				description: 'Bibliothèque graphique, audio et fenêtrage en C',
				url: 'https://www.raylib.com'
			},
			{
				name: 'Emscripten',
				license: 'MIT',
				description: 'Compilation vers WebAssembly pour la version web',
				url: 'https://emscripten.org'
			},
			{
				name: 'Rust',
				license: 'MIT OR Apache-2.0',
				description: 'Langage et bibliothèque standard',
				url: 'https://www.rust-lang.org'
			},
			{
				name: 'Kotlin',
				license: 'Apache-2.0',
				description: 'Bibliothèque standard et annotations JetBrains, embarquées dans l\'application Android',
				url: 'https://kotlinlang.org'
			},
			{
				name: 'SDL3',
				license: 'Zlib',
				description: 'Fenêtre, tactile et clavier, embarquée dans l\'application iOS',
				url: 'https://libsdl.org'
			}
		]
	},
	{
		id: 'rust',
		title: 'Bibliothèques Rust',
		intro: 'Dépendances directes du workspace cargo.',
		entries: [
		{ name: 'bluest', license: 'BSD-2-Clause OR Apache-2.0', description: 'Bluetooth basse consommation, côté invité', url: 'https://github.com/alexmoon/bluest' },
		{ name: 'bluer', license: 'BSD-2-Clause', description: 'Hôte Bluetooth sur Linux, avec BlueZ', url: 'https://github.com/bluez/bluer' },
		{ name: 'dbus', license: 'Apache-2.0 OR MIT', description: 'Liaison avec D-Bus, qui embarque libdbus (AFL-2.1) sur Linux', url: 'https://github.com/diwic/dbus-rs' },
		{ name: 'windows', license: 'MIT OR Apache-2.0', description: 'Interfaces Windows, dont le Bluetooth', url: 'https://github.com/microsoft/windows-rs' },
		{ name: 'objc2-core-bluetooth', license: 'Zlib OR Apache-2.0 OR MIT', description: 'Liaison du framework CoreBluetooth', url: 'https://crates.io/crates/objc2-core-bluetooth' },
		{ name: 'dispatch2', license: 'Zlib OR Apache-2.0 OR MIT', description: 'Liaison de Grand Central Dispatch', url: 'https://crates.io/crates/dispatch2' },
		{ name: 'jni', license: 'MIT OR Apache-2.0', description: 'Liaison avec Java sur Android', url: 'https://github.com/jni-rs/jni-rs' },
		{ name: 'raylib-rs', license: 'Zlib', description: 'Liaison Rust de raylib, paquets raylib et raylib-sys', url: 'https://github.com/raylib-rs/raylib-rs', packages: ['raylib', 'raylib-sys'] },
		{ name: 'sdl3-sys', license: 'Zlib', description: 'Liaison Rust de SDL3 sur iOS', url: 'https://codeberg.org/maia/sdl3-sys-rs' },
		{ name: 'serde', license: 'MIT OR Apache-2.0', description: 'Sérialisation', url: 'https://serde.rs' },
		{ name: 'serde_json', license: 'MIT OR Apache-2.0', description: 'Format JSON', url: 'https://crates.io/crates/serde_json' },
		{ name: 'postcard', license: 'MIT OR Apache-2.0', description: 'Format binaire compact', url: 'https://crates.io/crates/postcard' },
		{ name: 'lz4_flex', license: 'MIT', description: 'Compression LZ4', url: 'https://crates.io/crates/lz4_flex' },
		{ name: 'libm', license: 'MIT', description: 'Fonctions mathématiques identiques sur chaque plateforme', url: 'https://github.com/rust-lang/compiler-builtins' },
		{ name: 'thiserror', license: 'MIT OR Apache-2.0', description: 'Types d\'erreur', url: 'https://crates.io/crates/thiserror' },
		{ name: 'log', license: 'MIT OR Apache-2.0', description: 'Façade de journalisation', url: 'https://crates.io/crates/log' },
		{ name: 'env_logger', license: 'MIT OR Apache-2.0', description: 'Journalisation configurable', url: 'https://crates.io/crates/env_logger' },
		{ name: 'bitflags', license: 'MIT OR Apache-2.0', description: 'Champs de bits typés', url: 'https://crates.io/crates/bitflags' },
		{ name: 'tokio', license: 'MIT', description: 'Exécuteur asynchrone', url: 'https://crates.io/crates/tokio' },
		{ name: 'tokio-tungstenite', license: 'MIT', description: 'WebSocket asynchrone', url: 'https://crates.io/crates/tokio-tungstenite' },
		{ name: 'futures-util', license: 'MIT OR Apache-2.0', description: 'Outils pour flux asynchrones', url: 'https://crates.io/crates/futures-util' },
		{ name: 'webrtc', license: 'MIT OR Apache-2.0', description: 'Pair à pair WebRTC natif', url: 'https://webrtc.rs' },
		{ name: 'bytes', license: 'MIT', description: 'Tampons d\'octets', url: 'https://crates.io/crates/bytes' },
		{ name: 'async-trait', license: 'MIT OR Apache-2.0', description: 'Traits asynchrones', url: 'https://crates.io/crates/async-trait' },
		{ name: 'crossbeam-channel', license: 'MIT OR Apache-2.0', description: 'Canaux entre fils d\'exécution', url: 'https://crates.io/crates/crossbeam-channel' },
		{ name: 'anyhow', license: 'MIT OR Apache-2.0', description: 'Gestion d\'erreurs de l\'outillage', url: 'https://crates.io/crates/anyhow' },
		{ name: 'winreg', license: 'MIT', description: 'Registre Windows', url: 'https://crates.io/crates/winreg' },
		{ name: 'objc2', license: 'MIT', description: 'Liaison Objective-C', url: 'https://crates.io/crates/objc2' },
		{ name: 'objc2-foundation', license: 'MIT', description: 'Liaison du framework Foundation', url: 'https://crates.io/crates/objc2-foundation' },
		{ name: 'png', license: 'MIT OR Apache-2.0', description: 'Lecture et écriture PNG', url: 'https://crates.io/crates/png' },
		{ name: 'resvg', license: 'Apache-2.0 OR MIT', description: 'Rastérisation SVG des icônes', url: 'https://crates.io/crates/resvg' },
		{ name: 'flate2', license: 'MIT OR Apache-2.0', description: 'Compression gzip', url: 'https://crates.io/crates/flate2' },
		{ name: 'object', license: 'Apache-2.0 OR MIT', description: 'Lecture des fichiers objets par l\'outillage', url: 'https://crates.io/crates/object' },
		{ name: 'rustix', license: 'Apache-2.0 OR MIT', description: 'Appels Unix de l\'outillage', url: 'https://crates.io/crates/rustix' },
		{ name: 'proptest', license: 'MIT OR Apache-2.0', description: 'Tests par propriétés', url: 'https://crates.io/crates/proptest' },
		{ name: 'criterion', license: 'Apache-2.0 OR MIT', description: 'Benchmarks', url: 'https://crates.io/crates/criterion' }
		]
	},
	{
		id: 'web',
		title: 'Bibliothèques web',
		intro: 'Dépendances directes du site SvelteKit, en plus de la police et des icônes citées plus haut.',
		entries: [
		{ name: '@sveltejs/kit', license: 'MIT', description: 'Cadriciel du site', url: 'https://svelte.dev/docs/kit' },
		{ name: '@sveltejs/adapter-static', license: 'MIT', description: 'Génération statique', url: 'https://svelte.dev/docs/kit/adapter-static' },
		{ name: '@sveltejs/vite-plugin-svelte', license: 'MIT', description: 'Plugin Vite pour Svelte', url: 'https://github.com/sveltejs/vite-plugin-svelte' },
		{ name: 'svelte', license: 'MIT', description: 'Composants de l\'interface', url: 'https://svelte.dev' },
		{ name: 'svelte-check', license: 'MIT', description: 'Vérification des composants', url: 'https://github.com/sveltejs/language-tools' },
		{ name: 'Tailwind CSS', license: 'MIT', description: 'Styles utilitaires et plugin Vite', url: 'https://tailwindcss.com', packages: ['tailwindcss', '@tailwindcss/vite'] },
		{ name: 'daisyui', license: 'MIT', description: 'Composants et thèmes', url: 'https://daisyui.com' },
		{ name: 'vite', license: 'MIT', description: 'Outil de construction', url: 'https://vite.dev' },
		{ name: 'vitest', license: 'MIT', description: 'Tests unitaires', url: 'https://vitest.dev' },
		{ name: 'typescript', license: 'Apache-2.0', description: 'Typage statique', url: 'https://www.typescriptlang.org' },
		{ name: 'playwright', license: 'Apache-2.0', description: 'Captures et tests de navigateur', url: 'https://playwright.dev' },
		{ name: '@types/node', license: 'MIT', description: 'Types de Node.js', url: 'https://github.com/DefinitelyTyped/DefinitelyTyped' }
		]
	},
	{
		id: 'original',
		title: 'Art et sons originaux',
		intro:
			'Les sprites, la police bitmap du jeu et les effets sonores, synthétisés par le code, sont des créations originales faites pour Sand Fight.',
		entries: []
	}
];

export const creditedPackages = (): string[] =>
	creditSections.flatMap((section) =>
		section.entries.flatMap((entry) => [entry.name, ...(entry.packages ?? [])])
	);
