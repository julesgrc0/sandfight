import type { Messages } from './fr.ts';

export const bn: Messages = {
	seo: {
		homeTitle: 'Sand Fight - ধ্বংসযোগ্য বালির ওপর গোলন্দাজ যুদ্ধ',
		description: 'ধ্বংসযোগ্য বালুময় ভূমিতে গোলন্দাজ যুদ্ধ, ২ থেকে ৮ জন খেলোয়াড়, অনলাইনে বা বটের বিরুদ্ধে। ব্রাউজার, Windows, macOS, Linux, Android ও iOS-এ খেলুন।',
		creditsTitle: 'কৃতজ্ঞতা - Sand Fight',
		creditsDescription: 'Sand Fight-এ ব্যবহৃত ওপেন সোর্স উপকরণ: ফন্ট, আইকন, ইঞ্জিন ও লাইব্রেরি।',
		playTitle: 'খেলুন - Sand Fight',
		imageAlt: 'Sand Fight: ধ্বংসযোগ্য বালুময় ভূমিতে গোলন্দাজ যুদ্ধ',
		genreArtillery: 'গোলন্দাজ',
		genreStrategy: 'কৌশল',
		genreMultiplayer: 'মাল্টিপ্লেয়ার'
	},
	home: {
		lead: 'ধ্বংসযোগ্য বালুময় ভূমিতে গোলন্দাজ যুদ্ধ। ২ থেকে ৮ জন খেলোয়াড়, অনলাইনে বা বটের বিরুদ্ধে।',
		play: 'খেলুন',
		install: 'ইনস্টল করুন',
		offline: 'অফলাইনে পাওয়া যাবে',
		sandTitle: 'ধ্বংসযোগ্য বালি',
		sandText: 'প্রতিটি গোলা মাটি খুঁড়ে দেয়। বালি ধসে পড়ে, তরল গড়িয়ে যায়, কিছুই নিশ্চিত নয়।',
		onlineTitle: 'অনলাইন, পিয়ার টু পিয়ার',
		onlineText: 'কোড বা লিংক দিয়ে ঘর খুলুন, বন্ধুরা সরাসরি ব্রাউজার বা অ্যাপ থেকে যোগ দেবে।',
		botsTitle: 'বট ও স্থানীয় খেলা',
		botsText: 'একা বটের বিরুদ্ধে বা একই পর্দায় পালা করে খেলুন, ২ থেকে ৮ জন।',
		credits: 'কৃতজ্ঞতা'
	},
	taglines: {
		noel: 'শুভ বড়দিন!',
		'nouvel-an': 'শুভ নববর্ষ!',
		halloween: 'শুভ হ্যালোইন!',
		paques: 'শুভ ইস্টার!',
		'fete-nationale': 'ফ্রান্সের জাতীয় দিবসের শুভেচ্ছা!',
		'saint-valentin': 'শুভ ভ্যালেন্টাইন দিবস!'
	},
	update: {
		available: 'নতুন সংস্করণ পাওয়া যাচ্ছে',
		reload: 'আবার লোড করুন'
	},
	language: {
		label: 'ভাষা',
		auto: 'স্বয়ংক্রিয়'
	},
	install: {
		title: 'Sand Fight ইনস্টল করুন',
		yourDevice: 'আপনার ডিভাইস',
		windowsText: 'zip ফাইলটি খুলে sandfight.exe চালান।',
		download: 'ডাউনলোড করুন',
		macosText: 'আপনার প্রসেসরের সঙ্গে মানানসই সংস্করণ বেছে নিন।',
		linuxText: 'x86_64 প্রসেসরের জন্য tar.gz ফাইল।',
		androidReady: 'Android জানতে চাইলে ব্রাউজার থেকে ইনস্টলের অনুমতি দিন।',
		androidMissing: 'অ্যাপটি এখনও প্রকাশিত হয়নি: ব্রাউজারে খেলুন।',
		apk: 'APK ডাউনলোড করুন',
		iosTitle: 'iPhone ও iPad',
		iosText: 'কিছু ইনস্টল না করেই ব্রাউজারে খেলুন।',
		unsigned: 'স্বাক্ষরহীন প্যাকেজ, নিজে স্বাক্ষর করুন',
		browser: 'ব্রাউজারে খেলুন',
		commandLine: 'কমান্ড লাইন থেকে',
		system: 'সিস্টেম',
		copy: 'কপি করুন',
		copied: 'কমান্ড কপি হয়েছে',
		allVersions: 'সব সংস্করণ',
		version: (tag: string) => `সংস্করণ ${tag}`,
		versionOn: (tag: string, date: string) => `সংস্করণ ${tag}, তারিখ ${date}`,
		date: (day: string, month: string, year: string) => `${day}/${month}/${year}`,
		size: (megabytes: string) => `${megabytes} MB`,
		decimal: '.'
	},
	play: {
		loading: 'লোড হচ্ছে...',
		error: 'ত্রুটি',
		back: 'ফিরে যান',
		loadFailed: 'খেলাটি লোড করা যায়নি।',
		crashed: 'খেলাটি থেমে গেছে। আবার খেলতে পৃষ্ঠাটি পুনরায় লোড করুন।'
	},
	credits: {
		home: 'প্রচ্ছদ',
		title: 'কৃতজ্ঞতা',
		intro: 'Sand Fight মুক্ত উপকরণের ওপর তৈরি। নির্মাতা ও অবদানকারীদের ধন্যবাদ।',
		name: 'নাম',
		license: 'লাইসেন্স',
		usage: 'ব্যবহার',
		sections: {
			police: {
				title: 'ফন্ট',
				intro: 'সাইটটি Pixelify Sans ফন্ট ব্যবহার করে। Copyright 2021 The Pixelify Sans Project Authors, SIL Open Font License 1.1 লাইসেন্স।'
			},
			icones: {
				title: 'আইকন',
				intro: 'খেলা ও সাইটের আইকন Lucide থেকে নেওয়া (lucide-static 1.91.0, copyright 2026 Lucide Icons and Contributors)। কিছু আইকন Feather থেকে উদ্ভূত এবং তার MIT লাইসেন্সের অধীনও (copyright 2013-present Cole Bemis)। মূল SVG ও লাইসেন্সের পাঠ crates/sf-assets/vendor/lucide/-এ আছে।'
			},
			moteur: {
				title: 'ইঞ্জিন ও কম্পাইল টুলচেইন',
				intro: 'খেলাটি Rust-এ লেখা এবং raylib দিয়ে আঁকা, নেটিভ ও ব্রাউজার দুটিতেই।'
			},
			rust: {
				title: 'Rust লাইব্রেরি',
				intro: 'cargo workspace-এর সরাসরি নির্ভরতা।'
			},
			web: {
				title: 'ওয়েব লাইব্রেরি',
				intro: 'ওপরের ফন্ট ও আইকন ছাড়া SvelteKit সাইটের সরাসরি নির্ভরতা।'
			},
			original: {
				title: 'মৌলিক শিল্প ও শব্দ',
				intro: 'স্প্রাইট, খেলার বিটম্যাপ ফন্ট এবং কোডে তৈরি শব্দ প্রভাব Sand Fight-এর জন্য বানানো মৌলিক সৃষ্টি।'
			}
		},
		use: {
			pixelify: 'সাইটের পিক্সেল ফন্ট, প্যাকেজ @fontsource/pixelify-sans',
			lucide: 'খেলা ও সাইটের ইন্টারফেস আইকন, প্যাকেজ @lucide/svelte',
			feather: 'এই আইকনগুলোর উৎস: arrow-left, check, chevrons, info, link, lock, log-out, maximize, minus, plus, server, trash-2, triangle-alert ও x',
			raylib: 'C-তে লেখা গ্রাফিক্স, অডিও ও উইন্ডো লাইব্রেরি',
			emscripten: 'ওয়েব সংস্করণের জন্য WebAssembly-তে কম্পাইল',
			rust: 'ভাষা ও স্ট্যান্ডার্ড লাইব্রেরি',
			kotlin: 'Android অ্যাপে থাকা JetBrains-এর স্ট্যান্ডার্ড লাইব্রেরি ও অ্যানোটেশন',
			sdl3: 'উইন্ডো, স্পর্শ ও কিবোর্ড, iOS অ্যাপে অন্তর্ভুক্ত',
			bluest: 'কম শক্তির Bluetooth, অতিথি পক্ষ',
			bluer: 'BlueZ দিয়ে Linux-এ Bluetooth হোস্ট',
			dbus: 'D-Bus বাইন্ডিং, যা Linux-এ libdbus (AFL-2.1) যুক্ত করে',
			windows: 'Windows ইন্টারফেস, Bluetooth সহ',
			coreBluetooth: 'CoreBluetooth ফ্রেমওয়ার্কের বাইন্ডিং',
			dispatch: 'Grand Central Dispatch-এর বাইন্ডিং',
			jni: 'Android-এ Java বাইন্ডিং',
			raylibRs: 'raylib-এর Rust বাইন্ডিং, প্যাকেজ raylib ও raylib-sys',
			sdl3Sys: 'iOS-এ SDL3-এর Rust বাইন্ডিং',
			serde: 'সিরিয়ালাইজেশন',
			serdeJson: 'JSON ফরম্যাট',
			postcard: 'সংক্ষিপ্ত বাইনারি ফরম্যাট',
			lz4: 'LZ4 সংকোচন',
			libm: 'সব প্ল্যাটফর্মে অভিন্ন গাণিতিক ফাংশন',
			thiserror: 'ত্রুটির ধরন',
			log: 'লগিং ফ্যাসাড',
			envLogger: 'কনফিগারযোগ্য লগিং',
			bitflags: 'টাইপযুক্ত বিট ফিল্ড',
			tokio: 'অ্যাসিঙ্ক্রোনাস রানটাইম',
			tungstenite: 'অ্যাসিঙ্ক্রোনাস WebSocket',
			futures: 'অ্যাসিঙ্ক্রোনাস স্ট্রিমের সরঞ্জাম',
			webrtc: 'নেটিভ WebRTC পিয়ার টু পিয়ার',
			bytes: 'বাইট বাফার',
			asyncTrait: 'অ্যাসিঙ্ক্রোনাস trait',
			crossbeam: 'থ্রেডের মধ্যে চ্যানেল',
			anyhow: 'টুলিং-এর ত্রুটি ব্যবস্থাপনা',
			winreg: 'Windows রেজিস্ট্রি',
			objc2: 'Objective-C বাইন্ডিং',
			foundation: 'Foundation ফ্রেমওয়ার্কের বাইন্ডিং',
			png: 'PNG পড়া ও লেখা',
			resvg: 'SVG আইকন রাস্টারকরণ',
			flate2: 'gzip সংকোচন',
			object: 'টুলিং-এ অবজেক্ট ফাইল পড়া',
			rustix: 'টুলিং-এর Unix কল',
			signatures: 'অনলাইন খেলোয়াড়দের স্বাক্ষর',
			sha2: 'অনলাইন খেলার SHA-256 ডাইজেস্ট',
			getrandom: 'কী-এর জন্য সিস্টেমের এলোমেলোতা',
			proptest: 'বৈশিষ্ট্যভিত্তিক পরীক্ষা',
			criterion: 'বেঞ্চমার্ক',
			kit: 'সাইটের ফ্রেমওয়ার্ক',
			adapter: 'স্ট্যাটিক পেজ তৈরি',
			vitePlugin: 'Svelte-এর জন্য Vite প্লাগইন',
			svelte: 'ইন্টারফেস উপাদান',
			svelteCheck: 'উপাদান যাচাই',
			tailwind: 'ইউটিলিটি স্টাইল ও Vite প্লাগইন',
			daisyui: 'উপাদান ও থিম',
			vite: 'বিল্ড টুল',
			vitest: 'ইউনিট পরীক্ষা',
			typescript: 'স্ট্যাটিক টাইপিং',
			playwright: 'ব্রাউজারের স্ক্রিনশট ও পরীক্ষা',
			nodeTypes: 'Node.js-এর টাইপ'
		}
	}
};
