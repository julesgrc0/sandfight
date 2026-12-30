import type { Messages } from './fr.ts';

export const es: Messages = {
	seo: {
		homeTitle: 'Sand Fight - Artillería sobre arena destructible',
		description: 'Artillería sobre un terreno de arena destructible, de 2 a 8 jugadores, en línea o contra bots. Se juega en el navegador, en Windows, macOS, Linux, Android e iOS.',
		creditsTitle: 'Créditos - Sand Fight',
		creditsDescription: 'Los recursos de código abierto que usa Sand Fight: fuente, iconos, motor y bibliotecas.',
		playTitle: 'Jugar - Sand Fight',
		imageAlt: 'Sand Fight: artillería sobre un terreno de arena destructible',
		genreArtillery: 'Artillería',
		genreStrategy: 'Estrategia',
		genreMultiplayer: 'Multijugador'
	},
	home: {
		lead: 'Artillería sobre un terreno de arena destructible. De 2 a 8 jugadores, en línea o contra bots.',
		play: 'Jugar',
		install: 'Instalar',
		offline: 'Disponible sin conexión',
		sandTitle: 'Arena destructible',
		sandText: 'Cada disparo excava el terreno. La arena se derrumba, los líquidos fluyen, nada está garantizado.',
		onlineTitle: 'En línea, de igual a igual',
		onlineText: 'Crea una sala con un código o un enlace y tus amigos entran desde el navegador o la aplicación.',
		botsTitle: 'Bots y partida local',
		botsText: 'Juega solo contra bots o por turnos en la misma pantalla, de 2 a 8 jugadores.',
		credits: 'Créditos'
	},
	taglines: {
		noel: '¡Feliz Navidad!',
		'nouvel-an': '¡Feliz Año Nuevo!',
		halloween: '¡Feliz Halloween!',
		paques: '¡Felices Pascuas!',
		'fete-nationale': '¡Feliz Fiesta Nacional de Francia!',
		'saint-valentin': '¡Feliz San Valentín!'
	},
	update: {
		available: 'Nueva versión disponible',
		reload: 'Recargar'
	},
	language: {
		label: 'Idioma',
		auto: 'Automático'
	},
	install: {
		title: 'Instalar Sand Fight',
		yourDevice: 'Tu dispositivo',
		windowsText: 'Descomprime el archivo zip y ejecuta sandfight.exe.',
		download: 'Descargar',
		macosText: 'Elige la versión que corresponda a tu procesador.',
		linuxText: 'Archivo tar.gz para procesadores x86_64.',
		androidReady: 'Permite la instalación desde el navegador cuando Android lo pida.',
		androidMissing: 'La aplicación aún no está publicada: juega en el navegador.',
		apk: 'Descargar el APK',
		iosTitle: 'iPhone y iPad',
		iosText: 'Juega en el navegador, sin instalar nada.',
		unsigned: 'Paquete sin firmar, debes firmarlo tú',
		browser: 'Jugar en el navegador',
		commandLine: 'Desde la línea de comandos',
		system: 'Sistema',
		copy: 'Copiar',
		copied: 'Comando copiado',
		allVersions: 'Todas las versiones',
		version: (tag: string) => `Versión ${tag}`,
		versionOn: (tag: string, date: string) => `Versión ${tag} del ${date}`,
		date: (day: string, month: string, year: string) => `${day}/${month}/${year}`,
		size: (megabytes: string) => `${megabytes} MB`,
		decimal: ','
	},
	play: {
		loading: 'Cargando...',
		error: 'Error',
		back: 'Volver',
		loadFailed: 'No se pudo cargar el juego.',
		crashed: 'El juego se ha detenido. Recarga la página para volver a jugar.'
	},
	credits: {
		home: 'Inicio',
		title: 'Créditos',
		intro: 'Sand Fight se apoya en recursos libres. Gracias a sus autores y colaboradores.',
		name: 'Nombre',
		license: 'Licencia',
		usage: 'Uso',
		sections: {
			police: {
				title: 'Fuente',
				intro: 'El sitio usa la fuente Pixelify Sans. Copyright 2021 The Pixelify Sans Project Authors, licencia SIL Open Font License 1.1.'
			},
			icones: {
				title: 'Iconos',
				intro: 'Los iconos del juego y del sitio vienen de Lucide (lucide-static 1.91.0, copyright 2026 Lucide Icons and Contributors). Algunos derivan de Feather y también se rigen por su licencia MIT (copyright 2013-present Cole Bemis). Los SVG originales y el texto de las licencias están en crates/sf-assets/vendor/lucide/.'
			},
			moteur: {
				title: 'Motor y herramientas de compilación',
				intro: 'El juego está escrito en Rust y dibujado con raylib, tanto en nativo como en el navegador.'
			},
			rust: {
				title: 'Bibliotecas Rust',
				intro: 'Dependencias directas del workspace de cargo.'
			},
			web: {
				title: 'Bibliotecas web',
				intro: 'Dependencias directas del sitio SvelteKit, además de la fuente y los iconos citados arriba.'
			},
			original: {
				title: 'Arte y sonidos originales',
				intro: 'Los sprites, la fuente de mapa de bits del juego y los efectos de sonido, sintetizados por el código, son creaciones originales para Sand Fight.'
			}
		},
		use: {
			pixelify: 'Fuente pixelada del sitio, paquete @fontsource/pixelify-sans',
			lucide: 'Iconos de interfaz del juego y del sitio, paquete @lucide/svelte',
			feather: 'Origen de los iconos arrow-left, check, chevrons, info, link, lock, log-out, maximize, minus, plus, server, trash-2, triangle-alert y x',
			raylib: 'Biblioteca gráfica, de audio y de ventanas en C',
			emscripten: 'Compilación a WebAssembly para la versión web',
			rust: 'Lenguaje y biblioteca estándar',
			kotlin: 'Biblioteca estándar y anotaciones de JetBrains, incluidas en la aplicación Android',
			sdl3: 'Ventana, pantalla táctil y teclado, incluida en la aplicación iOS',
			bluest: 'Bluetooth de bajo consumo, lado invitado',
			bluer: 'Anfitrión Bluetooth en Linux, con BlueZ',
			dbus: 'Enlace con D-Bus, que incluye libdbus (AFL-2.1) en Linux',
			windows: 'Interfaces de Windows, incluido el Bluetooth',
			coreBluetooth: 'Enlace del framework CoreBluetooth',
			dispatch: 'Enlace de Grand Central Dispatch',
			jni: 'Enlace con Java en Android',
			raylibRs: 'Enlace Rust de raylib, paquetes raylib y raylib-sys',
			sdl3Sys: 'Enlace Rust de SDL3 en iOS',
			serde: 'Serialización',
			serdeJson: 'Formato JSON',
			postcard: 'Formato binario compacto',
			lz4: 'Compresión LZ4',
			libm: 'Funciones matemáticas idénticas en todas las plataformas',
			thiserror: 'Tipos de error',
			log: 'Fachada de registro',
			envLogger: 'Registro configurable',
			bitflags: 'Campos de bits tipados',
			tokio: 'Ejecutor asíncrono',
			tungstenite: 'WebSocket asíncrono',
			futures: 'Herramientas para flujos asíncronos',
			webrtc: 'WebRTC nativo de igual a igual',
			bytes: 'Búferes de bytes',
			asyncTrait: 'Traits asíncronos',
			crossbeam: 'Canales entre hilos',
			anyhow: 'Gestión de errores de las herramientas',
			winreg: 'Registro de Windows',
			objc2: 'Enlace con Objective-C',
			foundation: 'Enlace del framework Foundation',
			png: 'Lectura y escritura de PNG',
			resvg: 'Rasterizado de iconos SVG',
			flate2: 'Compresión gzip',
			object: 'Lectura de archivos objeto por las herramientas',
			rustix: 'Llamadas Unix de las herramientas',
			signatures: 'Firmas de los jugadores en línea',
			sha2: 'Huellas SHA-256 del juego en línea',
			getrandom: 'Azar del sistema para las claves',
			proptest: 'Pruebas basadas en propiedades',
			criterion: 'Benchmarks',
			kit: 'Framework del sitio',
			adapter: 'Generación estática',
			vitePlugin: 'Plugin de Vite para Svelte',
			svelte: 'Componentes de la interfaz',
			svelteCheck: 'Comprobación de componentes',
			tailwind: 'Estilos utilitarios y plugin de Vite',
			daisyui: 'Componentes y temas',
			vite: 'Herramienta de compilación',
			vitest: 'Pruebas unitarias',
			typescript: 'Tipado estático',
			playwright: 'Capturas y pruebas de navegador',
			nodeTypes: 'Tipos de Node.js'
		}
	}
};
