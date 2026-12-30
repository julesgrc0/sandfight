import type { Messages } from './fr.ts';

export const ru: Messages = {
	seo: {
		homeTitle: 'Sand Fight - Артиллерия на разрушаемом песке',
		description: 'Артиллерия на разрушаемой песчаной местности, от 2 до 8 игроков, по сети или против ботов. Играйте в браузере, на Windows, macOS, Linux, Android и iOS.',
		creditsTitle: 'Благодарности - Sand Fight',
		creditsDescription: 'Ресурсы с открытым кодом в Sand Fight: шрифт, значки, движок и библиотеки.',
		playTitle: 'Играть - Sand Fight',
		imageAlt: 'Sand Fight: артиллерия на разрушаемой песчаной местности',
		genreArtillery: 'Артиллерия',
		genreStrategy: 'Стратегия',
		genreMultiplayer: 'Многопользовательская'
	},
	home: {
		lead: 'Артиллерия на разрушаемой песчаной местности. От 2 до 8 игроков, по сети или против ботов.',
		play: 'Играть',
		install: 'Установить',
		offline: 'Доступно без сети',
		sandTitle: 'Разрушаемый песок',
		sandText: 'Каждый выстрел роет землю. Песок осыпается, жидкости текут, ничего не гарантировано.',
		onlineTitle: 'По сети, напрямую',
		onlineText: 'Создайте комнату по коду или ссылке, а друзья подключатся прямо из браузера или приложения.',
		botsTitle: 'Боты и локальная игра',
		botsText: 'Играйте в одиночку против ботов или по очереди на одном экране, от 2 до 8 игроков.',
		credits: 'Благодарности'
	},
	taglines: {
		noel: 'С Рождеством!',
		'nouvel-an': 'С Новым годом!',
		halloween: 'Счастливого Хэллоуина!',
		paques: 'Счастливой Пасхи!',
		'fete-nationale': 'С Днём взятия Бастилии!',
		'saint-valentin': 'С Днём святого Валентина!'
	},
	update: {
		available: 'Доступна новая версия',
		reload: 'Обновить'
	},
	language: {
		label: 'Язык',
		auto: 'Автоматически'
	},
	install: {
		title: 'Установить Sand Fight',
		yourDevice: 'Ваше устройство',
		windowsText: 'Распакуйте zip-архив и запустите sandfight.exe.',
		download: 'Скачать',
		macosText: 'Выберите версию под ваш процессор.',
		linuxText: 'Архив tar.gz для процессоров x86_64.',
		androidReady: 'Разрешите установку из браузера, когда Android спросит.',
		androidMissing: 'Приложение ещё не опубликовано: играйте в браузере.',
		apk: 'Скачать APK',
		iosTitle: 'iPhone и iPad',
		iosText: 'Играйте в браузере, ничего не устанавливая.',
		unsigned: 'Неподписанный пакет, подпишите его сами',
		browser: 'Играть в браузере',
		commandLine: 'Из командной строки',
		system: 'Система',
		copy: 'Копировать',
		copied: 'Команда скопирована',
		allVersions: 'Все версии',
		version: (tag: string) => `Версия ${tag}`,
		versionOn: (tag: string, date: string) => `Версия ${tag} от ${date}`,
		date: (day: string, month: string, year: string) => `${day}.${month}.${year}`,
		size: (megabytes: string) => `${megabytes} МБ`,
		decimal: ','
	},
	play: {
		loading: 'Загрузка...',
		error: 'Ошибка',
		back: 'Назад',
		loadFailed: 'Не удалось загрузить игру.',
		crashed: 'Игра остановилась. Перезагрузите страницу, чтобы сыграть снова.'
	},
	credits: {
		home: 'Главная',
		title: 'Благодарности',
		intro: 'Sand Fight построен на свободных ресурсах. Спасибо их авторам и участникам.',
		name: 'Название',
		license: 'Лицензия',
		usage: 'Назначение',
		sections: {
			police: {
				title: 'Шрифт',
				intro: 'Сайт использует шрифт Pixelify Sans. Copyright 2021 The Pixelify Sans Project Authors, лицензия SIL Open Font License 1.1.'
			},
			icones: {
				title: 'Значки',
				intro: 'Значки игры и сайта взяты из Lucide (lucide-static 1.91.0, copyright 2026 Lucide Icons and Contributors). Некоторые происходят из Feather и также подпадают под его лицензию MIT (copyright 2013-present Cole Bemis). Исходные SVG и тексты лицензий лежат в crates/sf-assets/vendor/lucide/.'
			},
			moteur: {
				title: 'Движок и инструменты сборки',
				intro: 'Игра написана на Rust и отрисовывается с помощью raylib, как нативно, так и в браузере.'
			},
			rust: {
				title: 'Библиотеки Rust',
				intro: 'Прямые зависимости рабочего пространства cargo.'
			},
			web: {
				title: 'Веб-библиотеки',
				intro: 'Прямые зависимости сайта на SvelteKit, помимо шрифта и значков, указанных выше.'
			},
			original: {
				title: 'Оригинальная графика и звуки',
				intro: 'Спрайты, растровый шрифт игры и звуковые эффекты, синтезируемые кодом, созданы специально для Sand Fight.'
			}
		},
		use: {
			pixelify: 'Пиксельный шрифт сайта, пакет @fontsource/pixelify-sans',
			lucide: 'Значки интерфейса игры и сайта, пакет @lucide/svelte',
			feather: 'Источник значков arrow-left, check, chevrons, info, link, lock, log-out, maximize, minus, plus, server, trash-2, triangle-alert и x',
			raylib: 'Библиотека графики, звука и окон на C',
			emscripten: 'Компиляция в WebAssembly для веб-версии',
			rust: 'Язык и стандартная библиотека',
			kotlin: 'Стандартная библиотека и аннотации JetBrains в приложении для Android',
			sdl3: 'Окно, сенсор и клавиатура в приложении для iOS',
			bluest: 'Bluetooth с низким энергопотреблением, сторона гостя',
			bluer: 'Bluetooth-хост на Linux на основе BlueZ',
			dbus: 'Привязка к D-Bus со встроенной libdbus (AFL-2.1) на Linux',
			windows: 'Интерфейсы Windows, включая Bluetooth',
			coreBluetooth: 'Привязка фреймворка CoreBluetooth',
			dispatch: 'Привязка Grand Central Dispatch',
			jni: 'Привязка к Java на Android',
			raylibRs: 'Привязка raylib для Rust, пакеты raylib и raylib-sys',
			sdl3Sys: 'Привязка SDL3 для Rust на iOS',
			serde: 'Сериализация',
			serdeJson: 'Формат JSON',
			postcard: 'Компактный двоичный формат',
			lz4: 'Сжатие LZ4',
			libm: 'Математические функции, одинаковые на всех платформах',
			thiserror: 'Типы ошибок',
			log: 'Фасад журналирования',
			envLogger: 'Настраиваемое журналирование',
			bitflags: 'Типизированные битовые поля',
			tokio: 'Асинхронная среда выполнения',
			tungstenite: 'Асинхронный WebSocket',
			futures: 'Инструменты для асинхронных потоков',
			webrtc: 'Нативный WebRTC напрямую между узлами',
			bytes: 'Буферы байтов',
			asyncTrait: 'Асинхронные трейты',
			crossbeam: 'Каналы между потоками',
			anyhow: 'Обработка ошибок инструментов',
			winreg: 'Реестр Windows',
			objc2: 'Привязка к Objective-C',
			foundation: 'Привязка фреймворка Foundation',
			png: 'Чтение и запись PNG',
			resvg: 'Растеризация значков SVG',
			flate2: 'Сжатие gzip',
			object: 'Чтение объектных файлов инструментами',
			rustix: 'Вызовы Unix в инструментах',
			signatures: 'Подписи игроков по сети',
			sha2: 'Хеши SHA-256 для игры по сети',
			getrandom: 'Системная случайность для ключей',
			proptest: 'Тесты на основе свойств',
			criterion: 'Бенчмарки',
			kit: 'Фреймворк сайта',
			adapter: 'Статическая генерация',
			vitePlugin: 'Плагин Vite для Svelte',
			svelte: 'Компоненты интерфейса',
			svelteCheck: 'Проверка компонентов',
			tailwind: 'Утилитарные стили и плагин Vite',
			daisyui: 'Компоненты и темы',
			vite: 'Инструмент сборки',
			vitest: 'Модульные тесты',
			typescript: 'Статическая типизация',
			playwright: 'Снимки и тесты в браузере',
			nodeTypes: 'Типы Node.js'
		}
	}
};
