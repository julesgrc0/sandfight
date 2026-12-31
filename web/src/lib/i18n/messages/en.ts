import type { Messages } from './fr.ts';

export const en: Messages = {
	seo: {
		homeTitle: 'Sand Fight - Artillery on destructible sand',
		description: 'Artillery on a destructible sand terrain, for 2 to 8 players, online or against bots. Playable in the browser, on Windows, macOS, Linux, Android and iOS.',
		creditsTitle: 'Credits - Sand Fight',
		creditsDescription: 'The open source resources used by Sand Fight: font, icons, engine and libraries.',
		playTitle: 'Play - Sand Fight',
		imageAlt: 'Sand Fight: artillery on a destructible sand terrain',
		genreArtillery: 'Artillery',
		genreStrategy: 'Strategy',
		genreMultiplayer: 'Multiplayer'
	},
	home: {
		lead: 'Artillery on a destructible sand terrain. 2 to 8 players, online or against bots.',
		play: 'Play',
		install: 'Install',
		offline: 'Available offline',
		sandTitle: 'Destructible sand',
		sandText: 'Every shot digs into the ground. Sand collapses, liquids flow, nothing is guaranteed.',
		onlineTitle: 'Online, peer to peer',
		onlineText: 'Host with a code or a link, your friends join straight from the browser or the app.',
		botsTitle: 'Bots and local games',
		botsText: 'Play alone against bots or take turns on the same screen, from 2 to 8 players.',
		credits: 'Credits'
	},
	taglines: {
		noel: 'Merry Christmas!',
		'nouvel-an': 'Happy New Year!',
		halloween: 'Happy Halloween!',
		paques: 'Happy Easter!',
		'fete-nationale': 'Happy Bastille Day!',
		'saint-valentin': "Happy Valentine's Day!"
	},
	update: {
		available: 'New version available',
		reload: 'Reload'
	},
	language: {
		label: 'Language',
		auto: 'Automatic'
	},
	install: {
		title: 'Install Sand Fight',
		yourDevice: 'Your device',
		windowsText: 'Zip archive to extract, then run sandfight.exe.',
		download: 'Download',
		macosText: 'Pick the version that matches your processor.',
		linuxText: 'tar.gz archive for x86_64 processors.',
		androidReady: 'Allow installation from the browser when Android asks.',
		androidMissing: 'The app is not published yet: play in the browser.',
		apk: 'Download the APK',
		iosTitle: 'iPhone and iPad',
		iosText: 'Play in the browser, with nothing to install.',
		unsigned: 'Unsigned package, to sign yourself',
		browser: 'Play in the browser',
		commandLine: 'From the command line',
		system: 'System',
		copy: 'Copy',
		copied: 'Command copied',
		allVersions: 'All versions',
		version: (tag: string) => `Version ${tag}`,
		versionOn: (tag: string, date: string) => `Version ${tag} of ${date}`,
		date: (day: string, month: string, year: string) => `${year}-${month}-${day}`,
		size: (megabytes: string) => `${megabytes} MB`,
		decimal: '.'
	},
	play: {
		loading: 'Loading...',
		error: 'Error',
		back: 'Back',
		loadFailed: 'Could not load the game.',
		crashed: 'The game stopped. Reload the page to play again.'
	},
	credits: {
		home: 'Home',
		title: 'Credits',
		intro: 'Sand Fight relies on free resources. Thanks to their authors and contributors.',
		name: 'Name',
		license: 'License',
		usage: 'Usage',
		sections: {
			police: {
				title: 'Font',
				intro: 'The site uses the Pixelify Sans font. Copyright 2021 The Pixelify Sans Project Authors, SIL Open Font License 1.1.'
			},
			icones: {
				title: 'Icons',
				intro: 'The icons of the game and the site come from Lucide (lucide-static 1.91.0, copyright 2026 Lucide Icons and Contributors). Some derive from Feather and are also covered by its MIT license (copyright 2013-present Cole Bemis). The original SVG files and the license texts are in crates/sf-assets/vendor/lucide/.'
			},
			moteur: {
				title: 'Engine and toolchain',
				intro: 'The game is written in Rust and drawn with raylib, both natively and in the browser.'
			},
			rust: {
				title: 'Rust libraries',
				intro: 'Direct dependencies of the cargo workspace.'
			},
			web: {
				title: 'Web libraries',
				intro: 'Direct dependencies of the SvelteKit site, besides the font and icons listed above.'
			},
			original: {
				title: 'Original art and sounds',
				intro: 'The sprites, the bitmap font of the game and the sound effects, synthesised by the code, are original works made for Sand Fight.'
			}
		},
		use: {
			pixelify: 'Pixel font of the site, package @fontsource/pixelify-sans',
			lucide: 'Interface icons of the game and the site, package @lucide/svelte',
			feather: 'Origin of the icons arrow-left, check, chevrons, info, link, lock, log-out, maximize, minus, plus, server, trash-2, triangle-alert and x',
			raylib: 'C library for graphics, audio and windowing',
			emscripten: 'Compilation to WebAssembly for the web version',
			rust: 'Language and standard library',
			kotlin: 'JetBrains standard library and annotations, shipped in the Android app',
			sdl3: 'Window, touch and keyboard, shipped in the iOS app',
			bluest: 'Bluetooth Low Energy, guest side',
			bluer: 'Bluetooth host on Linux, with BlueZ',
			dbus: 'D-Bus binding, which ships libdbus (AFL-2.1) on Linux',
			windows: 'Windows interfaces, including Bluetooth',
			coreBluetooth: 'Binding of the CoreBluetooth framework',
			dispatch: 'Binding of Grand Central Dispatch',
			jni: 'Java binding on Android',
			raylibRs: 'Rust binding of raylib, packages raylib and raylib-sys',
			sdl3Sys: 'Rust binding of SDL3 on iOS',
			serde: 'Serialisation',
			serdeJson: 'JSON format',
			postcard: 'Compact binary format',
			lz4: 'LZ4 compression',
			libm: 'Math functions identical on every platform',
			thiserror: 'Error types',
			log: 'Logging facade',
			envLogger: 'Configurable logging',
			bitflags: 'Typed bit fields',
			tokio: 'Asynchronous runtime',
			tungstenite: 'Asynchronous WebSocket',
			futures: 'Tools for asynchronous streams',
			webrtc: 'Native WebRTC peer to peer',
			bytes: 'Byte buffers',
			asyncTrait: 'Asynchronous traits',
			crossbeam: 'Channels between threads',
			anyhow: 'Error handling for the tooling',
			winreg: 'Windows registry',
			objc2: 'Objective-C binding',
			foundation: 'Binding of the Foundation framework',
			png: 'PNG reading and writing',
			resvg: 'SVG icon rasterisation',
			flate2: 'Gzip compression',
			object: 'Object file reading for the tooling',
			rustix: 'Unix calls of the tooling',
			signatures: 'Signatures of online players',
			sha2: 'SHA-256 digests for online play',
			getrandom: 'System randomness for keys',
			proptest: 'Property testing',
			criterion: 'Benchmarks',
			kit: 'Framework of the site',
			adapter: 'Static generation',
			vitePlugin: 'Vite plugin for Svelte',
			svelte: 'Interface components',
			svelteCheck: 'Component checking',
			tailwind: 'Utility styles and Vite plugin',
			daisyui: 'Components and themes',
			vite: 'Build tool',
			vitest: 'Unit tests',
			typescript: 'Static typing',
			playwright: 'Browser screenshots and tests',
			nodeTypes: 'Node.js types'
		}
	}
};
