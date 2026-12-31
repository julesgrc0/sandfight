import type { Messages } from './fr.ts';

export const pt: Messages = {
	seo: {
		homeTitle: 'Sand Fight - Artilharia em areia destrutível',
		description: 'Artilharia em um terreno de areia destrutível, de 2 a 8 jogadores, on-line ou contra bots. Jogável no navegador, no Windows, macOS, Linux, Android e iOS.',
		creditsTitle: 'Créditos - Sand Fight',
		creditsDescription: 'Os recursos de código aberto usados pelo Sand Fight: fonte, ícones, motor e bibliotecas.',
		playTitle: 'Jogar - Sand Fight',
		imageAlt: 'Sand Fight: artilharia em um terreno de areia destrutível',
		genreArtillery: 'Artilharia',
		genreStrategy: 'Estratégia',
		genreMultiplayer: 'Multijogador'
	},
	home: {
		lead: 'Artilharia em um terreno de areia destrutível. De 2 a 8 jogadores, on-line ou contra bots.',
		play: 'Jogar',
		install: 'Instalar',
		offline: 'Disponível off-line',
		sandTitle: 'Areia destrutível',
		sandText: 'Cada tiro cava o terreno. A areia desmorona, os líquidos escorrem, nada é garantido.',
		onlineTitle: 'On-line, ponto a ponto',
		onlineText: 'Crie uma sala com um código ou um link e seus amigos entram direto pelo navegador ou pelo aplicativo.',
		botsTitle: 'Bots e partida local',
		botsText: 'Jogue sozinho contra bots ou em turnos na mesma tela, de 2 a 8 jogadores.',
		credits: 'Créditos'
	},
	taglines: {
		noel: 'Feliz Natal!',
		'nouvel-an': 'Feliz Ano Novo!',
		halloween: 'Feliz Halloween!',
		paques: 'Feliz Páscoa!',
		'fete-nationale': 'Feliz Festa Nacional da França!',
		'saint-valentin': 'Feliz Dia dos Namorados!'
	},
	update: {
		available: 'Nova versão disponível',
		reload: 'Recarregar'
	},
	language: {
		label: 'Idioma',
		auto: 'Automático'
	},
	install: {
		title: 'Instalar o Sand Fight',
		yourDevice: 'Seu aparelho',
		windowsText: 'Extraia o arquivo zip e execute sandfight.exe.',
		download: 'Baixar',
		macosText: 'Escolha a versão que corresponde ao seu processador.',
		linuxText: 'Arquivo tar.gz para processadores x86_64.',
		androidReady: 'Permita a instalação pelo navegador quando o Android pedir.',
		androidMissing: 'O aplicativo ainda não foi publicado: jogue no navegador.',
		apk: 'Baixar o APK',
		iosTitle: 'iPhone e iPad',
		iosText: 'Jogue no navegador, sem instalar nada.',
		unsigned: 'Pacote sem assinatura, assine você mesmo',
		browser: 'Jogar no navegador',
		commandLine: 'Pela linha de comando',
		system: 'Sistema',
		copy: 'Copiar',
		copied: 'Comando copiado',
		allVersions: 'Todas as versões',
		version: (tag: string) => `Versão ${tag}`,
		versionOn: (tag: string, date: string) => `Versão ${tag} de ${date}`,
		date: (day: string, month: string, year: string) => `${day}/${month}/${year}`,
		size: (megabytes: string) => `${megabytes} MB`,
		decimal: ','
	},
	play: {
		loading: 'Carregando...',
		error: 'Erro',
		back: 'Voltar',
		loadFailed: 'Não foi possível carregar o jogo.',
		crashed: 'O jogo parou. Recarregue a página para jogar de novo.'
	},
	credits: {
		home: 'Início',
		title: 'Créditos',
		intro: 'O Sand Fight se apoia em recursos livres. Obrigado aos autores e colaboradores.',
		name: 'Nome',
		license: 'Licença',
		usage: 'Uso',
		sections: {
			police: {
				title: 'Fonte',
				intro: 'O site usa a fonte Pixelify Sans. Copyright 2021 The Pixelify Sans Project Authors, licença SIL Open Font License 1.1.'
			},
			icones: {
				title: 'Ícones',
				intro: 'Os ícones do jogo e do site vêm do Lucide (lucide-static 1.91.0, copyright 2026 Lucide Icons and Contributors). Alguns derivam do Feather e também seguem sua licença MIT (copyright 2013-present Cole Bemis). Os SVGs originais e o texto das licenças estão em crates/sf-assets/vendor/lucide/.'
			},
			moteur: {
				title: 'Motor e ferramentas de compilação',
				intro: 'O jogo é escrito em Rust e desenhado com raylib, tanto no nativo quanto no navegador.'
			},
			rust: {
				title: 'Bibliotecas Rust',
				intro: 'Dependências diretas do workspace do cargo.'
			},
			web: {
				title: 'Bibliotecas web',
				intro: 'Dependências diretas do site SvelteKit, além da fonte e dos ícones citados acima.'
			},
			original: {
				title: 'Arte e sons originais',
				intro: 'Os sprites, a fonte bitmap do jogo e os efeitos sonoros, sintetizados pelo código, são criações originais feitas para o Sand Fight.'
			}
		},
		use: {
			pixelify: 'Fonte pixelada do site, pacote @fontsource/pixelify-sans',
			lucide: 'Ícones de interface do jogo e do site, pacote @lucide/svelte',
			feather: 'Origem dos ícones arrow-left, check, chevrons, info, link, lock, log-out, maximize, minus, plus, server, trash-2, triangle-alert e x',
			raylib: 'Biblioteca gráfica, de áudio e de janelas em C',
			emscripten: 'Compilação para WebAssembly para a versão web',
			rust: 'Linguagem e biblioteca padrão',
			kotlin: 'Biblioteca padrão e anotações da JetBrains, incluídas no aplicativo Android',
			sdl3: 'Janela, toque e teclado, incluída no aplicativo iOS',
			bluest: 'Bluetooth de baixo consumo, lado convidado',
			bluer: 'Anfitrião Bluetooth no Linux, com BlueZ',
			dbus: 'Ligação com o D-Bus, que inclui libdbus (AFL-2.1) no Linux',
			windows: 'Interfaces do Windows, inclusive Bluetooth',
			coreBluetooth: 'Ligação do framework CoreBluetooth',
			dispatch: 'Ligação do Grand Central Dispatch',
			jni: 'Ligação com Java no Android',
			raylibRs: 'Ligação Rust da raylib, pacotes raylib e raylib-sys',
			sdl3Sys: 'Ligação Rust do SDL3 no iOS',
			serde: 'Serialização',
			serdeJson: 'Formato JSON',
			postcard: 'Formato binário compacto',
			lz4: 'Compressão LZ4',
			libm: 'Funções matemáticas idênticas em todas as plataformas',
			thiserror: 'Tipos de erro',
			log: 'Fachada de registro',
			envLogger: 'Registro configurável',
			bitflags: 'Campos de bits tipados',
			tokio: 'Executor assíncrono',
			tungstenite: 'WebSocket assíncrono',
			futures: 'Ferramentas para fluxos assíncronos',
			webrtc: 'WebRTC nativo ponto a ponto',
			bytes: 'Buffers de bytes',
			asyncTrait: 'Traits assíncronos',
			crossbeam: 'Canais entre threads',
			anyhow: 'Tratamento de erros das ferramentas',
			winreg: 'Registro do Windows',
			objc2: 'Ligação com Objective-C',
			foundation: 'Ligação do framework Foundation',
			png: 'Leitura e escrita de PNG',
			resvg: 'Rasterização de ícones SVG',
			flate2: 'Compressão gzip',
			object: 'Leitura de arquivos objeto pelas ferramentas',
			rustix: 'Chamadas Unix das ferramentas',
			signatures: 'Assinaturas dos jogadores online',
			sha2: 'Resumos SHA-256 do jogo online',
			getrandom: 'Aleatoriedade do sistema para as chaves',
			proptest: 'Testes baseados em propriedades',
			criterion: 'Benchmarks',
			kit: 'Framework do site',
			adapter: 'Geração estática',
			vitePlugin: 'Plugin do Vite para Svelte',
			svelte: 'Componentes da interface',
			svelteCheck: 'Verificação de componentes',
			tailwind: 'Estilos utilitários e plugin do Vite',
			daisyui: 'Componentes e temas',
			vite: 'Ferramenta de build',
			vitest: 'Testes unitários',
			typescript: 'Tipagem estática',
			playwright: 'Capturas e testes de navegador',
			nodeTypes: 'Tipos do Node.js'
		}
	}
};
