---
name: sandfight-web
description: Construire et tester la version web (wasm32-unknown-emscripten) de Sand Fight.
---

# Version web de Sand Fight

Toutes les commandes se lancent depuis la racine du workspace.

- emsdk doit se trouver dans `~/emsdk` ou dans le dossier indiqué par `EMSDK`.
- `cargo xtask web --release` construit sandfight.js et sandfight.wasm dans `target/web-dist` et échoue si le gzip dépasse de plus de 1 % `web_gzip_bytes` (`docs/perf-budgets.json`).
- Release : std recompilée en compact (`rust-src` requis), raylib en `-Oz`, sha2 compact ; changer les options C refait raylib (témoin `c-flags`), pas un cargo à la main ; `wasm_order.rs` range ensuite les fonctions.
- Plantage : la release n'affiche aucun message de panique ; la page montre "Le jeu s'est arrêté" sur `WebAssembly.RuntimeError` (`web/src/lib/play/crash.ts`).
- `cargo xtask site --release` copie ce dossier dans `web/static/game/` et construit le site.
- `cargo xtask web --watch` sert la page de jeu (http://localhost:5173/play) et reconstruit le wasm à chaque modification de `crates/`.
- `bun run preview` dans `web/` sert le site (BASE_PATH vide en local) ; le jeu est sur /play.

Essais automatiques, dans `web/`, sur le site servi (`E2E_URL=<adresse>`, http://localhost:4173 par défaut ; `CHROMIUM_PATH` choisit le navigateur) :

- `bun run test:e2e` : quitter la page de jeu ; `bun run test:stage` : clavier, écran tactile, orientation et taille de la page de jeu ;
- `bun run test:audio` : le son repart après une interruption, pas après un toucher annulé ; `bun run test:online` : une partie en ligne entre deux navigateurs ; `bun run test:bluetooth` : le Bluetooth Web avec un faux `navigator.bluetooth` ;
- `bun run test:draws` : les appels de dessin de chaque écran.

- Les parcours par coordonnées nomment chaque clic et échouent si l'écran ne change pas ; la molette se teste sur la leçon Terre.
- Un site `--release` n'a pas de liste de scènes : `cargo xtask shots` veut un site de développement (pas de `--no-build` après une release).

Avant un essai, vérifier que la taille de `/game/sandfight.wasm` servie est celle du fichier construit : `bun run preview` a déjà servi un ancien wasm.

Vérification dans le navigateur avec le Playwright MCP :

1. naviguer vers l'adresse affichée par `bun run preview` suivie de /play (http://localhost:4173/play par défaut ; vérifier qu'aucun autre serveur n'occupe le port) ;
2. attendre que le menu du jeu soit rendu ;
3. prendre une capture d'écran et la faire lire par un agent `explorateur` ;
4. lire les messages de la console : aucune erreur.

Pièges (docs/research/raylib-rs.md, section 10, points 1 à 8). Les points 1 à 3 sont réglés par `cargo xtask web` et `.cargo/config.toml` : ne lancer cargo à la main pour le web que dans le même environnement.

1. `EMCC_CFLAGS` doit être défini, même vide, sinon build.rs panique sur la cible emscripten.
2. Définir `BINDGEN_EXTRA_CLANG_ARGS_wasm32_unknown_emscripten` vers le sysroot emscripten, sinon bindgen ne trouve pas `math.h`.
3. `-sUSE_GLFW=3` est obligatoire ; `RUSTFLAGS` dans l'environnement remplace silencieusement les rustflags de la configuration.
4. `simulate_infinite_loop = true` corrompt l'état et gèle l'onglet : utiliser `false`.
5. Ne pas utiliser `window_should_close()` ni `set_target_fps` sur le web : utiliser la boucle `emscripten_set_main_loop_arg`.
6. `get_clipboard_text()` fait avorter l'application sur le web : le garder derrière `#[cfg(not(target_os = "emscripten"))]`.
7. L'audio web ne se débloque que sur un `click` ou `touchend` : miniaudio reprend seul l'AudioContext au premier `click` ou `touchend` dans la page, un clic dans le menu du jeu suffit.
8. Un appui et un relâchement dans la même frame sont invisibles pour `is_key_pressed`, `is_mouse_button_pressed` et raygui : maintenir les touches et boutons au moins une frame (150 ms) dans les tests automatisés.
