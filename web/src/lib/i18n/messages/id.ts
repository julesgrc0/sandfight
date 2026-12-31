import type { Messages } from './fr.ts';

export const id: Messages = {
	seo: {
		homeTitle: 'Sand Fight - Artileri di pasir yang bisa hancur',
		description: 'Artileri di medan pasir yang bisa hancur, untuk 2 sampai 8 pemain, daring atau melawan bot. Bisa dimainkan di peramban, Windows, macOS, Linux, Android, dan iOS.',
		creditsTitle: 'Kredit - Sand Fight',
		creditsDescription: 'Sumber daya sumber terbuka yang dipakai Sand Fight: fon, ikon, mesin, dan pustaka.',
		playTitle: 'Main - Sand Fight',
		imageAlt: 'Sand Fight: artileri di medan pasir yang bisa hancur',
		genreArtillery: 'Artileri',
		genreStrategy: 'Strategi',
		genreMultiplayer: 'Multipemain'
	},
	home: {
		lead: 'Artileri di medan pasir yang bisa hancur. 2 sampai 8 pemain, daring atau melawan bot.',
		play: 'Main',
		install: 'Pasang',
		offline: 'Tersedia luring',
		sandTitle: 'Pasir yang bisa hancur',
		sandText: 'Setiap tembakan menggali tanah. Pasir longsor, cairan mengalir, tidak ada yang pasti.',
		onlineTitle: 'Daring, antarperangkat',
		onlineText: 'Buat ruang dengan kode atau tautan, teman Anda bergabung langsung dari peramban atau aplikasi.',
		botsTitle: 'Bot dan permainan lokal',
		botsText: 'Main sendiri melawan bot atau bergiliran di layar yang sama, dari 2 sampai 8 pemain.',
		credits: 'Kredit'
	},
	taglines: {
		noel: 'Selamat Natal!',
		'nouvel-an': 'Selamat Tahun Baru!',
		halloween: 'Selamat Halloween!',
		paques: 'Selamat Paskah!',
		'fete-nationale': 'Selamat Hari Nasional Prancis!',
		'saint-valentin': 'Selamat Hari Valentine!'
	},
	update: {
		available: 'Versi baru tersedia',
		reload: 'Muat ulang'
	},
	language: {
		label: 'Bahasa',
		auto: 'Otomatis'
	},
	install: {
		title: 'Pasang Sand Fight',
		yourDevice: 'Perangkat Anda',
		windowsText: 'Ekstrak arsip zip, lalu jalankan sandfight.exe.',
		download: 'Unduh',
		macosText: 'Pilih versi yang sesuai dengan prosesor Anda.',
		linuxText: 'Arsip tar.gz untuk prosesor x86_64.',
		androidReady: 'Izinkan pemasangan dari peramban saat Android memintanya.',
		androidMissing: 'Aplikasi belum diterbitkan: mainkan di peramban.',
		apk: 'Unduh APK',
		iosTitle: 'iPhone dan iPad',
		iosText: 'Main di peramban, tanpa memasang apa pun.',
		unsigned: 'Paket tanpa tanda tangan, tanda tangani sendiri',
		browser: 'Main di peramban',
		commandLine: 'Lewat baris perintah',
		system: 'Sistem',
		copy: 'Salin',
		copied: 'Perintah disalin',
		allVersions: 'Semua versi',
		version: (tag: string) => `Versi ${tag}`,
		versionOn: (tag: string, date: string) => `Versi ${tag} tanggal ${date}`,
		date: (day: string, month: string, year: string) => `${day}/${month}/${year}`,
		size: (megabytes: string) => `${megabytes} MB`,
		decimal: ','
	},
	play: {
		loading: 'Memuat...',
		error: 'Galat',
		back: 'Kembali',
		loadFailed: 'Gagal memuat permainan.',
		crashed: 'Permainan berhenti. Muat ulang halaman untuk bermain lagi.'
	},
	credits: {
		home: 'Beranda',
		title: 'Kredit',
		intro: 'Sand Fight dibangun di atas sumber daya bebas. Terima kasih kepada para pembuat dan kontributornya.',
		name: 'Nama',
		license: 'Lisensi',
		usage: 'Kegunaan',
		sections: {
			police: {
				title: 'Fon',
				intro: 'Situs ini memakai fon Pixelify Sans. Copyright 2021 The Pixelify Sans Project Authors, lisensi SIL Open Font License 1.1.'
			},
			icones: {
				title: 'Ikon',
				intro: 'Ikon permainan dan situs berasal dari Lucide (lucide-static 1.91.0, copyright 2026 Lucide Icons and Contributors). Sebagian diturunkan dari Feather dan juga tunduk pada lisensi MIT-nya (copyright 2013-present Cole Bemis). Berkas SVG asli dan teks lisensi ada di crates/sf-assets/vendor/lucide/.'
			},
			moteur: {
				title: 'Mesin dan perangkat kompilasi',
				intro: 'Permainan ditulis dengan Rust dan digambar dengan raylib, baik secara native maupun di peramban.'
			},
			rust: {
				title: 'Pustaka Rust',
				intro: 'Dependensi langsung workspace cargo.'
			},
			web: {
				title: 'Pustaka web',
				intro: 'Dependensi langsung situs SvelteKit, selain fon dan ikon yang disebut di atas.'
			},
			original: {
				title: 'Seni dan suara asli',
				intro: 'Sprite, fon bitmap permainan, dan efek suara yang disintesis oleh kode adalah karya asli yang dibuat untuk Sand Fight.'
			}
		},
		use: {
			pixelify: 'Fon piksel situs, paket @fontsource/pixelify-sans',
			lucide: 'Ikon antarmuka permainan dan situs, paket @lucide/svelte',
			feather: 'Asal ikon arrow-left, check, chevrons, info, link, lock, log-out, maximize, minus, plus, server, trash-2, triangle-alert, dan x',
			raylib: 'Pustaka grafis, audio, dan jendela dalam C',
			emscripten: 'Kompilasi ke WebAssembly untuk versi web',
			rust: 'Bahasa dan pustaka standar',
			kotlin: 'Pustaka standar dan anotasi JetBrains, disertakan dalam aplikasi Android',
			sdl3: 'Jendela, sentuhan, dan papan tombol, disertakan dalam aplikasi iOS',
			bluest: 'Bluetooth hemat energi, sisi tamu',
			bluer: 'Host Bluetooth di Linux, dengan BlueZ',
			dbus: 'Pengikat D-Bus, yang menyertakan libdbus (AFL-2.1) di Linux',
			windows: 'Antarmuka Windows, termasuk Bluetooth',
			coreBluetooth: 'Pengikat framework CoreBluetooth',
			dispatch: 'Pengikat Grand Central Dispatch',
			jni: 'Pengikat Java di Android',
			raylibRs: 'Pengikat Rust untuk raylib, paket raylib dan raylib-sys',
			sdl3Sys: 'Pengikat Rust untuk SDL3 di iOS',
			serde: 'Serialisasi',
			serdeJson: 'Format JSON',
			postcard: 'Format biner ringkas',
			lz4: 'Kompresi LZ4',
			libm: 'Fungsi matematika yang sama di setiap platform',
			thiserror: 'Tipe galat',
			log: 'Fasad pencatatan log',
			envLogger: 'Pencatatan log yang bisa dikonfigurasi',
			bitflags: 'Bidang bit bertipe',
			tokio: 'Runtime asinkron',
			tungstenite: 'WebSocket asinkron',
			futures: 'Alat untuk aliran asinkron',
			webrtc: 'WebRTC native antarperangkat',
			bytes: 'Penyangga byte',
			asyncTrait: 'Trait asinkron',
			crossbeam: 'Kanal antar utas',
			anyhow: 'Penanganan galat perkakas',
			winreg: 'Registri Windows',
			objc2: 'Pengikat Objective-C',
			foundation: 'Pengikat framework Foundation',
			png: 'Baca dan tulis PNG',
			resvg: 'Rasterisasi ikon SVG',
			flate2: 'Kompresi gzip',
			object: 'Pembacaan berkas objek oleh perkakas',
			rustix: 'Panggilan Unix perkakas',
			signatures: 'Tanda tangan pemain daring',
			sha2: 'Ringkasan SHA-256 untuk permainan daring',
			getrandom: 'Keacakan sistem untuk kunci',
			proptest: 'Pengujian berbasis properti',
			criterion: 'Tolok ukur',
			kit: 'Framework situs',
			adapter: 'Pembuatan statis',
			vitePlugin: 'Plugin Vite untuk Svelte',
			svelte: 'Komponen antarmuka',
			svelteCheck: 'Pemeriksaan komponen',
			tailwind: 'Gaya utilitas dan plugin Vite',
			daisyui: 'Komponen dan tema',
			vite: 'Alat build',
			vitest: 'Pengujian unit',
			typescript: 'Pengetikan statis',
			playwright: 'Tangkapan layar dan pengujian peramban',
			nodeTypes: 'Tipe Node.js'
		}
	}
};
