import type { Messages } from './fr.ts';

export const zh: Messages = {
	seo: {
		homeTitle: 'Sand Fight - 可破坏沙地上的火炮对战',
		description: '在可破坏的沙地上进行火炮对战，支持 2 到 8 名玩家，可联机或对战机器人。可在浏览器、Windows、macOS、Linux、Android 和 iOS 上游玩。',
		creditsTitle: '鸣谢 - Sand Fight',
		creditsDescription: 'Sand Fight 使用的开源资源：字体、图标、引擎和程序库。',
		playTitle: '开始游戏 - Sand Fight',
		imageAlt: 'Sand Fight：可破坏沙地上的火炮对战',
		genreArtillery: '火炮',
		genreStrategy: '策略',
		genreMultiplayer: '多人游戏'
	},
	home: {
		lead: '可破坏沙地上的火炮对战。2 到 8 名玩家，可联机或对战机器人。',
		play: '开始游戏',
		install: '安装',
		offline: '可离线使用',
		sandTitle: '可破坏的沙地',
		sandText: '每一炮都会挖开地面。沙子会坍塌，液体会流动，一切皆有可能。',
		onlineTitle: '联机，点对点',
		onlineText: '用房间码或链接创建房间，朋友可直接从浏览器或应用加入。',
		botsTitle: '机器人与本地对局',
		botsText: '单人对战机器人，或在同一屏幕上轮流游玩，支持 2 到 8 名玩家。',
		credits: '鸣谢'
	},
	taglines: {
		noel: '圣诞快乐！',
		'nouvel-an': '新年快乐！',
		halloween: '万圣节快乐！',
		paques: '复活节快乐！',
		'fete-nationale': '法国国庆快乐！',
		'saint-valentin': '情人节快乐！'
	},
	update: {
		available: '有新版本可用',
		reload: '重新加载'
	},
	language: {
		label: '语言',
		auto: '自动'
	},
	install: {
		title: '安装 Sand Fight',
		yourDevice: '你的设备',
		windowsText: '解压 zip 压缩包，然后运行 sandfight.exe。',
		download: '下载',
		macosText: '请选择与你的处理器匹配的版本。',
		linuxText: '适用于 x86_64 处理器的 tar.gz 压缩包。',
		androidReady: '当 Android 询问时，请允许从浏览器安装。',
		androidMissing: '应用尚未发布：请在浏览器中游玩。',
		apk: '下载 APK',
		iosTitle: 'iPhone 和 iPad',
		iosText: '直接在浏览器中游玩，无需安装。',
		unsigned: '未签名的安装包，需自行签名',
		browser: '在浏览器中游玩',
		commandLine: '命令行安装',
		system: '系统',
		copy: '复制',
		copied: '命令已复制',
		allVersions: '所有版本',
		version: (tag: string) => `版本 ${tag}`,
		versionOn: (tag: string, date: string) => `版本 ${tag}，发布于 ${date}`,
		date: (day: string, month: string, year: string) => `${year}-${month}-${day}`,
		size: (megabytes: string) => `${megabytes} MB`,
		decimal: '.'
	},
	play: {
		loading: '加载中...',
		error: '错误',
		back: '返回',
		loadFailed: '无法加载游戏。',
		crashed: '游戏已停止。请刷新页面后重新游玩。'
	},
	credits: {
		home: '首页',
		title: '鸣谢',
		intro: 'Sand Fight 基于自由资源构建。感谢各位作者和贡献者。',
		name: '名称',
		license: '许可证',
		usage: '用途',
		sections: {
			police: {
				title: '字体',
				intro: '本站使用 Pixelify Sans 字体。Copyright 2021 The Pixelify Sans Project Authors，SIL Open Font License 1.1 许可证。'
			},
			icones: {
				title: '图标',
				intro: '游戏和网站的图标来自 Lucide（lucide-static 1.91.0，copyright 2026 Lucide Icons and Contributors）。部分图标源自 Feather，同时适用其 MIT 许可证（copyright 2013-present Cole Bemis）。原始 SVG 文件和许可证文本位于 crates/sf-assets/vendor/lucide/。'
			},
			moteur: {
				title: '引擎与工具链',
				intro: '游戏用 Rust 编写，使用 raylib 绘制，原生版和浏览器版皆然。'
			},
			rust: {
				title: 'Rust 程序库',
				intro: 'cargo 工作区的直接依赖。'
			},
			web: {
				title: 'Web 程序库',
				intro: 'SvelteKit 网站的直接依赖（不含上面列出的字体和图标）。'
			},
			original: {
				title: '原创美术与音效',
				intro: '精灵图、游戏的点阵字体以及由代码合成的音效，均为 Sand Fight 原创。'
			}
		},
		use: {
			pixelify: '网站的像素字体，软件包 @fontsource/pixelify-sans',
			lucide: '游戏和网站的界面图标，软件包 @lucide/svelte',
			feather: '以下图标的来源：arrow-left、check、chevrons、info、link、lock、log-out、maximize、minus、plus、server、trash-2、triangle-alert 和 x',
			raylib: 'C 语言的图形、音频和窗口库',
			emscripten: '为网页版编译到 WebAssembly',
			rust: '语言与标准库',
			kotlin: 'JetBrains 标准库和注解，内置于 Android 应用',
			sdl3: '窗口、触摸和键盘，内置于 iOS 应用',
			bluest: '低功耗蓝牙，加入方',
			bluer: 'Linux 上的蓝牙主机端，基于 BlueZ',
			dbus: 'D-Bus 绑定，在 Linux 上内置 libdbus（AFL-2.1）',
			windows: 'Windows 接口，包括蓝牙',
			coreBluetooth: 'CoreBluetooth 框架绑定',
			dispatch: 'Grand Central Dispatch 绑定',
			jni: 'Android 上的 Java 绑定',
			raylibRs: 'raylib 的 Rust 绑定，软件包 raylib 和 raylib-sys',
			sdl3Sys: 'iOS 上 SDL3 的 Rust 绑定',
			serde: '序列化',
			serdeJson: 'JSON 格式',
			postcard: '紧凑二进制格式',
			lz4: 'LZ4 压缩',
			libm: '各平台结果一致的数学函数',
			thiserror: '错误类型',
			log: '日志门面',
			envLogger: '可配置的日志',
			bitflags: '类型化位域',
			tokio: '异步运行时',
			tungstenite: '异步 WebSocket',
			futures: '异步流工具',
			webrtc: '原生 WebRTC 点对点',
			bytes: '字节缓冲区',
			asyncTrait: '异步 trait',
			crossbeam: '线程间通道',
			anyhow: '工具链的错误处理',
			winreg: 'Windows 注册表',
			objc2: 'Objective-C 绑定',
			foundation: 'Foundation 框架绑定',
			png: 'PNG 读写',
			resvg: 'SVG 图标栅格化',
			flate2: 'Gzip 压缩',
			object: '工具链读取目标文件',
			rustix: '工具链的 Unix 调用',
			signatures: '在线玩家的签名',
			sha2: '在线对战的 SHA-256 摘要',
			getrandom: '用于密钥的系统随机数',
			proptest: '基于属性的测试',
			criterion: '性能基准',
			kit: '网站框架',
			adapter: '静态生成',
			vitePlugin: 'Svelte 的 Vite 插件',
			svelte: '界面组件',
			svelteCheck: '组件检查',
			tailwind: '实用样式与 Vite 插件',
			daisyui: '组件与主题',
			vite: '构建工具',
			vitest: '单元测试',
			typescript: '静态类型',
			playwright: '浏览器截图与测试',
			nodeTypes: 'Node.js 类型'
		}
	}
};
