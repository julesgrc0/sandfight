import type { Messages } from './fr.ts';

export const hi: Messages = {
	seo: {
		homeTitle: 'Sand Fight - टूटने वाली रेत पर तोपखाना',
		description: 'टूटने वाली रेतीली ज़मीन पर तोपखाना, 2 से 8 खिलाड़ी, ऑनलाइन या बॉट के खिलाफ़। ब्राउज़र, Windows, macOS, Linux, Android और iOS पर खेलें।',
		creditsTitle: 'श्रेय - Sand Fight',
		creditsDescription: 'Sand Fight में इस्तेमाल हुए ओपन सोर्स संसाधन: फ़ॉन्ट, आइकन, इंजन और लाइब्रेरी।',
		playTitle: 'खेलें - Sand Fight',
		imageAlt: 'Sand Fight: टूटने वाली रेतीली ज़मीन पर तोपखाना',
		genreArtillery: 'तोपखाना',
		genreStrategy: 'रणनीति',
		genreMultiplayer: 'मल्टीप्लेयर'
	},
	home: {
		lead: 'टूटने वाली रेतीली ज़मीन पर तोपखाना। 2 से 8 खिलाड़ी, ऑनलाइन या बॉट के खिलाफ़।',
		play: 'खेलें',
		install: 'इंस्टॉल करें',
		offline: 'ऑफ़लाइन उपलब्ध',
		sandTitle: 'टूटने वाली रेत',
		sandText: 'हर गोला ज़मीन खोदता है। रेत ढहती है, तरल बहते हैं, कुछ भी तय नहीं।',
		onlineTitle: 'ऑनलाइन, पीयर टू पीयर',
		onlineText: 'कोड या लिंक से कमरा बनाएँ, दोस्त सीधे ब्राउज़र या ऐप से जुड़ें।',
		botsTitle: 'बॉट और स्थानीय खेल',
		botsText: 'अकेले बॉट के खिलाफ़ खेलें या एक ही स्क्रीन पर बारी-बारी से, 2 से 8 खिलाड़ी।',
		credits: 'श्रेय'
	},
	taglines: {
		noel: 'क्रिसमस की शुभकामनाएँ!',
		'nouvel-an': 'नया साल मुबारक!',
		halloween: 'हैलोवीन की शुभकामनाएँ!',
		paques: 'ईस्टर की शुभकामनाएँ!',
		'fete-nationale': 'फ़्रांस के राष्ट्रीय दिवस की शुभकामनाएँ!',
		'saint-valentin': 'वैलेंटाइन दिवस की शुभकामनाएँ!'
	},
	update: {
		available: 'नया संस्करण उपलब्ध है',
		reload: 'फिर से लोड करें'
	},
	language: {
		label: 'भाषा',
		auto: 'स्वचालित'
	},
	install: {
		title: 'Sand Fight इंस्टॉल करें',
		yourDevice: 'आपका डिवाइस',
		windowsText: 'zip फ़ाइल खोलें, फिर sandfight.exe चलाएँ।',
		download: 'डाउनलोड करें',
		macosText: 'अपने प्रोसेसर से मेल खाता संस्करण चुनें।',
		linuxText: 'x86_64 प्रोसेसर के लिए tar.gz फ़ाइल।',
		androidReady: 'Android पूछे तो ब्राउज़र से इंस्टॉल की अनुमति दें।',
		androidMissing: 'ऐप अभी प्रकाशित नहीं हुआ है: ब्राउज़र में खेलें।',
		apk: 'APK डाउनलोड करें',
		iosTitle: 'iPhone और iPad',
		iosText: 'कुछ भी इंस्टॉल किए बिना ब्राउज़र में खेलें।',
		unsigned: 'बिना हस्ताक्षर वाला पैकेज, खुद हस्ताक्षर करें',
		browser: 'ब्राउज़र में खेलें',
		commandLine: 'कमांड लाइन से',
		system: 'सिस्टम',
		copy: 'कॉपी करें',
		copied: 'कमांड कॉपी हुई',
		allVersions: 'सभी संस्करण',
		version: (tag: string) => `संस्करण ${tag}`,
		versionOn: (tag: string, date: string) => `संस्करण ${tag}, दिनांक ${date}`,
		date: (day: string, month: string, year: string) => `${day}/${month}/${year}`,
		size: (megabytes: string) => `${megabytes} MB`,
		decimal: '.'
	},
	play: {
		loading: 'लोड हो रहा है...',
		error: 'त्रुटि',
		back: 'वापस',
		loadFailed: 'खेल लोड नहीं हो सका।',
		crashed: 'खेल रुक गया। फिर से खेलने के लिए पेज दोबारा लोड करें।'
	},
	credits: {
		home: 'मुखपृष्ठ',
		title: 'श्रेय',
		intro: 'Sand Fight मुक्त संसाधनों पर बना है। उनके रचयिताओं और योगदानकर्ताओं को धन्यवाद।',
		name: 'नाम',
		license: 'लाइसेंस',
		usage: 'उपयोग',
		sections: {
			police: {
				title: 'फ़ॉन्ट',
				intro: 'साइट Pixelify Sans फ़ॉन्ट का उपयोग करती है। Copyright 2021 The Pixelify Sans Project Authors, SIL Open Font License 1.1 लाइसेंस।'
			},
			icones: {
				title: 'आइकन',
				intro: 'खेल और साइट के आइकन Lucide से हैं (lucide-static 1.91.0, copyright 2026 Lucide Icons and Contributors)। कुछ Feather से लिए गए हैं और उसके MIT लाइसेंस के अधीन भी हैं (copyright 2013-present Cole Bemis)। मूल SVG और लाइसेंस के पाठ crates/sf-assets/vendor/lucide/ में हैं।'
			},
			moteur: {
				title: 'इंजन और कंपाइल टूलचेन',
				intro: 'खेल Rust में लिखा गया है और raylib से बनाया जाता है, नेटिव और ब्राउज़र दोनों में।'
			},
			rust: {
				title: 'Rust लाइब्रेरी',
				intro: 'cargo workspace की प्रत्यक्ष निर्भरताएँ।'
			},
			web: {
				title: 'वेब लाइब्रेरी',
				intro: 'ऊपर बताए फ़ॉन्ट और आइकन के अलावा SvelteKit साइट की प्रत्यक्ष निर्भरताएँ।'
			},
			original: {
				title: 'मौलिक कला और ध्वनियाँ',
				intro: 'स्प्राइट, खेल का बिटमैप फ़ॉन्ट और कोड से बने ध्वनि प्रभाव Sand Fight के लिए बनाई गई मौलिक रचनाएँ हैं।'
			}
		},
		use: {
			pixelify: 'साइट का पिक्सेल फ़ॉन्ट, पैकेज @fontsource/pixelify-sans',
			lucide: 'खेल और साइट के इंटरफ़ेस आइकन, पैकेज @lucide/svelte',
			feather: 'इन आइकन का स्रोत: arrow-left, check, chevrons, info, link, lock, log-out, maximize, minus, plus, server, trash-2, triangle-alert और x',
			raylib: 'C में ग्राफ़िक्स, ऑडियो और विंडो लाइब्रेरी',
			emscripten: 'वेब संस्करण के लिए WebAssembly में कंपाइल',
			rust: 'भाषा और मानक लाइब्रेरी',
			kotlin: 'Android ऐप में शामिल JetBrains की मानक लाइब्रेरी और एनोटेशन',
			sdl3: 'विंडो, टच और कीबोर्ड, iOS ऐप में शामिल',
			bluest: 'कम ऊर्जा वाला Bluetooth, अतिथि पक्ष',
			bluer: 'Linux पर Bluetooth होस्ट, BlueZ के साथ',
			dbus: 'D-Bus बाइंडिंग, जो Linux पर libdbus (AFL-2.1) शामिल करती है',
			windows: 'Windows इंटरफ़ेस, Bluetooth सहित',
			coreBluetooth: 'CoreBluetooth फ़्रेमवर्क की बाइंडिंग',
			dispatch: 'Grand Central Dispatch की बाइंडिंग',
			jni: 'Android पर Java बाइंडिंग',
			raylibRs: 'raylib की Rust बाइंडिंग, पैकेज raylib और raylib-sys',
			sdl3Sys: 'iOS पर SDL3 की Rust बाइंडिंग',
			serde: 'सीरियलाइज़ेशन',
			serdeJson: 'JSON प्रारूप',
			postcard: 'सघन बाइनरी प्रारूप',
			lz4: 'LZ4 संपीड़न',
			libm: 'हर प्लेटफ़ॉर्म पर एक जैसे गणितीय फ़ंक्शन',
			thiserror: 'त्रुटि के प्रकार',
			log: 'लॉगिंग फ़साड',
			envLogger: 'विन्यास योग्य लॉगिंग',
			bitflags: 'टाइप वाले बिट फ़ील्ड',
			tokio: 'एसिंक्रोनस रनटाइम',
			tungstenite: 'एसिंक्रोनस WebSocket',
			futures: 'एसिंक्रोनस स्ट्रीम के औज़ार',
			webrtc: 'नेटिव WebRTC पीयर टू पीयर',
			bytes: 'बाइट बफ़र',
			asyncTrait: 'एसिंक्रोनस trait',
			crossbeam: 'थ्रेड के बीच चैनल',
			anyhow: 'टूलिंग की त्रुटि संभाल',
			winreg: 'Windows रजिस्ट्री',
			objc2: 'Objective-C बाइंडिंग',
			foundation: 'Foundation फ़्रेमवर्क की बाइंडिंग',
			png: 'PNG पढ़ना और लिखना',
			resvg: 'SVG आइकन का रास्टराइज़ेशन',
			flate2: 'gzip संपीड़न',
			object: 'टूलिंग द्वारा ऑब्जेक्ट फ़ाइलें पढ़ना',
			rustix: 'टूलिंग की Unix कॉल',
			signatures: 'ऑनलाइन खिलाड़ियों के हस्ताक्षर',
			sha2: 'ऑनलाइन खेल के SHA-256 डाइजेस्ट',
			getrandom: 'कुंजियों के लिए सिस्टम की यादृच्छिकता',
			proptest: 'गुणधर्म आधारित परीक्षण',
			criterion: 'बेंचमार्क',
			kit: 'साइट का फ़्रेमवर्क',
			adapter: 'स्थिर पेज निर्माण',
			vitePlugin: 'Svelte के लिए Vite प्लगइन',
			svelte: 'इंटरफ़ेस घटक',
			svelteCheck: 'घटकों की जाँच',
			tailwind: 'यूटिलिटी स्टाइल और Vite प्लगइन',
			daisyui: 'घटक और थीम',
			vite: 'बिल्ड टूल',
			vitest: 'यूनिट परीक्षण',
			typescript: 'स्थिर टाइपिंग',
			playwright: 'ब्राउज़र स्क्रीनशॉट और परीक्षण',
			nodeTypes: 'Node.js के टाइप'
		}
	}
};
