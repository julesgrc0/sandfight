import type { Messages } from './fr.ts';

export const ar: Messages = {
	seo: {
		homeTitle: 'Sand Fight - مدفعية على رمال قابلة للتدمير',
		description: 'لعبة مدفعية على أرض رملية قابلة للتدمير، من 2 إلى 8 لاعبين، عبر الإنترنت أو ضد الروبوتات. تعمل في المتصفح وعلى Windows وmacOS وLinux وAndroid وiOS.',
		creditsTitle: 'الشكر والتقدير - Sand Fight',
		creditsDescription: 'الموارد مفتوحة المصدر التي تستخدمها Sand Fight: الخط والأيقونات والمحرك والمكتبات.',
		playTitle: 'العب - Sand Fight',
		imageAlt: 'Sand Fight: مدفعية على أرض رملية قابلة للتدمير',
		genreArtillery: 'مدفعية',
		genreStrategy: 'استراتيجية',
		genreMultiplayer: 'متعددة اللاعبين'
	},
	home: {
		lead: 'لعبة مدفعية على أرض رملية قابلة للتدمير. من 2 إلى 8 لاعبين، عبر الإنترنت أو ضد الروبوتات.',
		play: 'العب',
		install: 'تثبيت',
		offline: 'متاحة دون اتصال',
		sandTitle: 'رمال قابلة للتدمير',
		sandText: 'كل قذيفة تحفر الأرض. الرمل ينهار والسوائل تسيل ولا شيء مضمون.',
		onlineTitle: 'عبر الإنترنت، من جهاز إلى جهاز',
		onlineText: 'أنشئ غرفة برمز أو رابط، وينضم أصدقاؤك مباشرة من المتصفح أو التطبيق.',
		botsTitle: 'الروبوتات واللعب المحلي',
		botsText: 'العب وحدك ضد الروبوتات أو بالتناوب على الشاشة نفسها، من 2 إلى 8 لاعبين.',
		credits: 'الشكر والتقدير'
	},
	taglines: {
		noel: 'عيد ميلاد مجيد!',
		'nouvel-an': 'سنة جديدة سعيدة!',
		halloween: 'هالوين سعيد!',
		paques: 'فصح سعيد!',
		'fete-nationale': 'عيد وطني فرنسي سعيد!',
		'saint-valentin': 'عيد حب سعيد!'
	},
	update: {
		available: 'يتوفر إصدار جديد',
		reload: 'إعادة التحميل'
	},
	language: {
		label: 'اللغة',
		auto: 'تلقائي'
	},
	install: {
		title: 'تثبيت Sand Fight',
		yourDevice: 'جهازك',
		windowsText: 'فك ضغط ملف zip ثم شغّل sandfight.exe.',
		download: 'تنزيل',
		macosText: 'اختر الإصدار المناسب لمعالجك.',
		linuxText: 'أرشيف tar.gz لمعالجات x86_64.',
		androidReady: 'اسمح بالتثبيت من المتصفح عندما يطلب Android ذلك.',
		androidMissing: 'لم يُنشر التطبيق بعد: العب في المتصفح.',
		apk: 'تنزيل ملف APK',
		iosTitle: 'iPhone وiPad',
		iosText: 'العب في المتصفح دون تثبيت أي شيء.',
		unsigned: 'حزمة غير موقعة، وقّعها بنفسك',
		browser: 'العب في المتصفح',
		commandLine: 'من سطر الأوامر',
		system: 'النظام',
		copy: 'نسخ',
		copied: 'تم نسخ الأمر',
		allVersions: 'كل الإصدارات',
		version: (tag: string) => `الإصدار ${tag}`,
		versionOn: (tag: string, date: string) => `الإصدار ${tag} بتاريخ ${date}`,
		date: (day: string, month: string, year: string) => `${day}/${month}/${year}`,
		size: (megabytes: string) => `${megabytes} MB`,
		decimal: '.'
	},
	play: {
		loading: 'جارٍ التحميل...',
		error: 'خطأ',
		back: 'رجوع',
		loadFailed: 'تعذر تحميل اللعبة.',
		crashed: 'توقفت اللعبة. أعد تحميل الصفحة للعب من جديد.'
	},
	credits: {
		home: 'الرئيسية',
		title: 'الشكر والتقدير',
		intro: 'تعتمد Sand Fight على موارد حرة. شكرا لمؤلفيها والمساهمين فيها.',
		name: 'الاسم',
		license: 'الرخصة',
		usage: 'الاستخدام',
		sections: {
			police: {
				title: 'الخط',
				intro: 'يستخدم الموقع خط Pixelify Sans. Copyright 2021 The Pixelify Sans Project Authors، رخصة SIL Open Font License 1.1.'
			},
			icones: {
				title: 'الأيقونات',
				intro: 'أيقونات اللعبة والموقع من Lucide (lucide-static 1.91.0, copyright 2026 Lucide Icons and Contributors). بعضها مشتق من Feather ويخضع أيضا لرخصة MIT الخاصة به (copyright 2013-present Cole Bemis). ملفات SVG الأصلية ونصوص الرخص في crates/sf-assets/vendor/lucide/.'
			},
			moteur: {
				title: 'المحرك وأدوات البناء',
				intro: 'اللعبة مكتوبة بلغة Rust ومرسومة بمكتبة raylib، في النسخة الأصلية وفي المتصفح.'
			},
			rust: {
				title: 'مكتبات Rust',
				intro: 'الاعتماديات المباشرة لمساحة عمل cargo.'
			},
			web: {
				title: 'مكتبات الويب',
				intro: 'الاعتماديات المباشرة لموقع SvelteKit، إضافة إلى الخط والأيقونات المذكورة أعلاه.'
			},
			original: {
				title: 'رسوم وأصوات أصلية',
				intro: 'الرسوم وخط اللعبة النقطي والمؤثرات الصوتية التي يولدها الكود أعمال أصلية صُنعت من أجل Sand Fight.'
			}
		},
		use: {
			pixelify: 'خط البكسل للموقع، الحزمة @fontsource/pixelify-sans',
			lucide: 'أيقونات واجهة اللعبة والموقع، الحزمة @lucide/svelte',
			feather: 'مصدر الأيقونات arrow-left وcheck وchevrons وinfo وlink وlock وlog-out وmaximize وminus وplus وserver وtrash-2 وtriangle-alert وx',
			raylib: 'مكتبة رسوم وصوت ونوافذ بلغة C',
			emscripten: 'الترجمة إلى WebAssembly لنسخة الويب',
			rust: 'اللغة والمكتبة القياسية',
			kotlin: 'مكتبة JetBrains القياسية وتعليقاتها التوضيحية، مضمنة في تطبيق Android',
			sdl3: 'النافذة واللمس ولوحة المفاتيح، مضمنة في تطبيق iOS',
			bluest: 'Bluetooth منخفض الطاقة، جهة الضيف',
			bluer: 'مضيف Bluetooth على Linux باستخدام BlueZ',
			dbus: 'ربط مع D-Bus، ويتضمن libdbus (AFL-2.1) على Linux',
			windows: 'واجهات Windows، ومنها Bluetooth',
			coreBluetooth: 'ربط إطار العمل CoreBluetooth',
			dispatch: 'ربط Grand Central Dispatch',
			jni: 'ربط مع Java على Android',
			raylibRs: 'ربط Rust لمكتبة raylib، الحزمتان raylib وraylib-sys',
			sdl3Sys: 'ربط Rust لمكتبة SDL3 على iOS',
			serde: 'التسلسل',
			serdeJson: 'تنسيق JSON',
			postcard: 'تنسيق ثنائي مدمج',
			lz4: 'ضغط LZ4',
			libm: 'دوال رياضية متطابقة على كل المنصات',
			thiserror: 'أنواع الأخطاء',
			log: 'واجهة التسجيل',
			envLogger: 'تسجيل قابل للضبط',
			bitflags: 'حقول بتات محددة النوع',
			tokio: 'منفذ غير متزامن',
			tungstenite: 'WebSocket غير متزامن',
			futures: 'أدوات للتدفقات غير المتزامنة',
			webrtc: 'WebRTC أصلي من جهاز إلى جهاز',
			bytes: 'مخازن البايتات',
			asyncTrait: 'سمات غير متزامنة',
			crossbeam: 'قنوات بين الخيوط',
			anyhow: 'معالجة أخطاء الأدوات',
			winreg: 'سجل Windows',
			objc2: 'ربط Objective-C',
			foundation: 'ربط إطار العمل Foundation',
			png: 'قراءة PNG وكتابتها',
			resvg: 'تحويل أيقونات SVG إلى صور نقطية',
			flate2: 'ضغط gzip',
			object: 'قراءة ملفات الكائنات بواسطة الأدوات',
			rustix: 'استدعاءات Unix في الأدوات',
			signatures: 'توقيعات اللاعبين عبر الإنترنت',
			sha2: 'بصمات SHA-256 للعب عبر الإنترنت',
			getrandom: 'عشوائية النظام للمفاتيح',
			proptest: 'اختبارات قائمة على الخصائص',
			criterion: 'قياس الأداء',
			kit: 'إطار عمل الموقع',
			adapter: 'توليد صفحات ثابتة',
			vitePlugin: 'إضافة Vite لـ Svelte',
			svelte: 'مكونات الواجهة',
			svelteCheck: 'فحص المكونات',
			tailwind: 'أنماط مساعدة وإضافة Vite',
			daisyui: 'المكونات والسمات',
			vite: 'أداة البناء',
			vitest: 'اختبارات الوحدة',
			typescript: 'كتابة ثابتة للأنواع',
			playwright: 'لقطات واختبارات المتصفح',
			nodeTypes: 'أنواع Node.js'
		}
	}
};
