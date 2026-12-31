export const fr = {
	seo: {
		homeTitle: 'Sand Fight - Artillerie sur sable destructible',
		description: 'Artillerie sur terrain de sable destructible, de 2 à 8 joueurs, en ligne ou contre des bots. Jouable dans le navigateur, sur Windows, macOS, Linux, Android et iOS.',
		creditsTitle: 'Crédits - Sand Fight',
		creditsDescription: 'Les ressources open source utilisées par Sand Fight : police, icônes, moteur et bibliothèques.',
		playTitle: 'Jouer - Sand Fight',
		imageAlt: 'Sand Fight : artillerie sur terrain de sable destructible',
		genreArtillery: 'Artillerie',
		genreStrategy: 'Stratégie',
		genreMultiplayer: 'Multijoueur'
	},
	home: {
		lead: 'Artillerie sur terrain de sable destructible. De 2 à 8 joueurs, en ligne ou contre des bots.',
		play: 'Jouer',
		install: 'Installer',
		offline: 'Disponible hors ligne',
		sandTitle: 'Sable destructible',
		sandText: "Chaque tir creuse le terrain. Le sable s'effondre, les liquides coulent, rien n'est garanti.",
		onlineTitle: 'En ligne, pair à pair',
		onlineText: "Hébergez avec un code ou un lien, vos amis rejoignent directement depuis le navigateur ou l'application.",
		botsTitle: 'Bots et partie locale',
		botsText: 'Jouez seul contre des bots ou à tour de rôle sur le même écran, de 2 à 8 joueurs.',
		credits: 'Crédits'
	},
	taglines: {
		noel: 'Joyeux Noël !',
		'nouvel-an': 'Bonne année !',
		halloween: 'Joyeux Halloween !',
		paques: 'Joyeuses Pâques !',
		'fete-nationale': 'Bonne fête nationale !',
		'saint-valentin': 'Joyeuse Saint-Valentin !'
	},
	update: {
		available: 'Nouvelle version disponible',
		reload: 'Recharger'
	},
	language: {
		label: 'Langue',
		auto: 'Automatique'
	},
	install: {
		title: 'Installer Sand Fight',
		yourDevice: 'Votre appareil',
		windowsText: 'Archive zip à décompresser, puis lancez sandfight.exe.',
		download: 'Télécharger',
		macosText: 'Choisissez la version qui correspond à votre processeur.',
		linuxText: 'Archive tar.gz pour processeurs x86_64.',
		androidReady: "Autorisez l'installation depuis le navigateur quand Android le demande.",
		androidMissing: "L'application n'est pas encore publiée : jouez dans le navigateur.",
		apk: "Télécharger l'APK",
		iosTitle: 'iPhone et iPad',
		iosText: 'Jouez dans le navigateur, sans rien installer.',
		unsigned: 'Paquet non signé, à signer vous-même',
		browser: 'Jouer dans le navigateur',
		commandLine: 'En ligne de commande',
		system: 'Système',
		copy: 'Copier',
		copied: 'Commande copiée',
		allVersions: 'Toutes les versions',
		version: (tag: string) => `Version ${tag}`,
		versionOn: (tag: string, date: string) => `Version ${tag} du ${date}`,
		date: (day: string, month: string, year: string) => `${day}/${month}/${year}`,
		size: (megabytes: string) => `${megabytes} Mo`,
		decimal: ','
	},
	play: {
		loading: 'Chargement...',
		error: 'Erreur',
		back: 'Retour',
		loadFailed: 'Impossible de charger le jeu.',
		crashed: "Le jeu s'est arrêté. Rechargez la page pour rejouer."
	},
	credits: {
		home: 'Accueil',
		title: 'Crédits',
		intro: 'Sand Fight repose sur des ressources libres. Merci à leurs auteurs et à leurs contributeurs.',
		name: 'Nom',
		license: 'Licence',
		usage: 'Usage',
		sections: {
			police: {
				title: 'Police',
				intro: 'Le site utilise la police Pixelify Sans. Copyright 2021 The Pixelify Sans Project Authors, licence SIL Open Font License 1.1.'
			},
			icones: {
				title: 'Icônes',
				intro: "Les icônes du jeu et du site viennent de Lucide (lucide-static 1.91.0, copyright 2026 Lucide Icons and Contributors). Certaines dérivent de Feather et relèvent aussi de sa licence MIT (copyright 2013-present Cole Bemis). Les SVG d'origine et le texte des licences sont dans crates/sf-assets/vendor/lucide/."
			},
			moteur: {
				title: 'Moteur et chaîne de compilation',
				intro: 'Le jeu est écrit en Rust et dessiné avec raylib, en natif comme dans le navigateur.'
			},
			rust: {
				title: 'Bibliothèques Rust',
				intro: 'Dépendances directes du workspace cargo.'
			},
			web: {
				title: 'Bibliothèques web',
				intro: 'Dépendances directes du site SvelteKit, en plus de la police et des icônes citées plus haut.'
			},
			original: {
				title: 'Art et sons originaux',
				intro: 'Les sprites, la police bitmap du jeu et les effets sonores, synthétisés par le code, sont des créations originales faites pour Sand Fight.'
			}
		},
		use: {
			pixelify: 'Police pixel du site, paquet @fontsource/pixelify-sans',
			lucide: "Icônes d'interface du jeu et du site, paquet @lucide/svelte",
			feather: 'Origine des icônes arrow-left, check, chevrons, info, link, lock, log-out, maximize, minus, plus, server, trash-2, triangle-alert et x',
			raylib: 'Bibliothèque graphique, audio et fenêtrage en C',
			emscripten: 'Compilation vers WebAssembly pour la version web',
			rust: 'Langage et bibliothèque standard',
			kotlin: "Bibliothèque standard et annotations JetBrains, embarquées dans l'application Android",
			sdl3: "Fenêtre, tactile et clavier, embarquée dans l'application iOS",
			bluest: 'Bluetooth basse consommation, côté invité',
			bluer: 'Hôte Bluetooth sur Linux, avec BlueZ',
			dbus: 'Liaison avec D-Bus, qui embarque libdbus (AFL-2.1) sur Linux',
			windows: 'Interfaces Windows, dont le Bluetooth',
			coreBluetooth: 'Liaison du framework CoreBluetooth',
			dispatch: 'Liaison de Grand Central Dispatch',
			jni: 'Liaison avec Java sur Android',
			raylibRs: 'Liaison Rust de raylib, paquets raylib et raylib-sys',
			sdl3Sys: 'Liaison Rust de SDL3 sur iOS',
			serde: 'Sérialisation',
			serdeJson: 'Format JSON',
			postcard: 'Format binaire compact',
			lz4: 'Compression LZ4',
			libm: 'Fonctions mathématiques identiques sur chaque plateforme',
			thiserror: "Types d'erreur",
			log: 'Façade de journalisation',
			envLogger: 'Journalisation configurable',
			bitflags: 'Champs de bits typés',
			tokio: 'Exécuteur asynchrone',
			tungstenite: 'WebSocket asynchrone',
			futures: 'Outils pour flux asynchrones',
			webrtc: 'Pair à pair WebRTC natif',
			bytes: "Tampons d'octets",
			asyncTrait: 'Traits asynchrones',
			crossbeam: "Canaux entre fils d'exécution",
			anyhow: "Gestion d'erreurs de l'outillage",
			winreg: 'Registre Windows',
			objc2: 'Liaison Objective-C',
			foundation: 'Liaison du framework Foundation',
			png: 'Lecture et écriture PNG',
			resvg: 'Rastérisation SVG des icônes',
			flate2: 'Compression gzip',
			object: "Lecture des fichiers objets par l'outillage",
			rustix: "Appels Unix de l'outillage",
			signatures: 'Signatures des joueurs en ligne',
			sha2: 'Empreintes SHA-256 du jeu en ligne',
			getrandom: 'Aléa du système pour les clés',
			proptest: 'Tests par propriétés',
			criterion: 'Benchmarks',
			kit: 'Cadriciel du site',
			adapter: 'Génération statique',
			vitePlugin: 'Plugin Vite pour Svelte',
			svelte: "Composants de l'interface",
			svelteCheck: 'Vérification des composants',
			tailwind: 'Styles utilitaires et plugin Vite',
			daisyui: 'Composants et thèmes',
			vite: 'Outil de construction',
			vitest: 'Tests unitaires',
			typescript: 'Typage statique',
			playwright: 'Captures et tests de navigateur',
			nodeTypes: 'Types de Node.js'
		}
	}
};

export type Messages = typeof fr;
