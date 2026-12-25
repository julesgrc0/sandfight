# SAND FIGHT

Jeu d'artillerie 2 à 4 joueurs sur un terrain de sable destructible (Rust + raylib), jouable en natif, dans le navigateur (wasm32-unknown-emscripten) et en ligne en pair à pair (WebRTC).

## Structure

- `crates/` : workspace cargo. `sf-core` et `sf-sim` (simulation déterministe), `sf-game` (règles), `sf-net`, `sf-session`, `sf-signal` (réseau et signalisation), `sf-assets` (sprites, police, sons, icônes Lucide), `sf-app` (application raylib ; `crates/sf-app/js/sf_net.js` est la bibliothèque JS emscripten de la version web).
- `xtask/` : outillage (`cargo xtask ci | test | slot | web | sheets | site | package | mobile`).
- `web/` : site SvelteKit (landing page, jeu plein écran sur `/play`, scripts d'installation `/sh` et `/ps`).
- `docs/` : ARCHITECTURE (mécanismes et graphes d'état), PERF (rapport et objectifs), ASSETS, research.
- Les plans, briefs et rapports de travail vont dans `.superpowers/` (non versionné) et ne sont jamais committés.

## Commandes

- Rust : `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask test`, `cargo xtask ci`.
- Tests : `cargo xtask test` ne relance que les tests qu'une modification peut toucher ; `--quick` saute ceux de plus d'une seconde pendant l'écriture ; `--no-cache` relance tout. Avant un commit : `cargo xtask ci`, qui lance tous les tests concernés, lents compris. Un nouveau test d'intégration est un module de `tests/suite/` de sa crate, jamais un fichier à côté.
- Résident : après une commande `test` ou `ci`, un processus vérifie chaque enregistrement en arrière-plan et la commande suivante lit son verdict. Modifier, puis lancer la commande à part : elle répond alors tout de suite. `cargo xtask resident status | stop` ; `SANDFIGHT_RESIDENT=non` s'en passe.
- Espaces de travail : `cargo xtask slot open <branche> [base]` ouvre la branche dans un worktree permanent, qui garde son `target` d'une branche à l'autre (un emplacement neuf reçoit une copie liée du `target` le plus proche), et affiche son chemin ; `slot close <branche>` le libère, `slot refresh` place les emplacements libres sur `origin/main` et les compile, `slot list` les montre.
- CI GitHub : une pull request ne lance que Linux et le web. Une étiquette `windows`, `macos`, `android` ou `ios` y lance un passage de ce système : en poser une quand le changement le touche. Sur main, tous les systèmes passent tant que le dépôt est public.
- Web : `cargo xtask web --release` (sortie `target/web-dist` : sandfight.js et sandfight.wasm ; échoue si la taille gzip dépasse de plus de 1 % le budget de `docs/perf-budgets.json`), test manuel via `cargo xtask site` puis `bun run preview` dans `web/`.
- Site : toujours `bun` (jamais npm, pnpm ou yarn) dans `web/` : `bun install`, `bun run dev`, `bun run check`, `bun run build`, `bun run verify` (contrôle dans l'état de la CI, sans `static/game/` ; inclus dans `cargo xtask ci`). `cargo xtask site --release` construit le wasm, le copie dans `web/static/game/` et construit le site.

## Site web

- SvelteKit avec `adapter-static`, Svelte 5 (runes uniquement : `$state`, `$derived`, `$effect`, `$props`), TypeScript strict.
- Style : Tailwind CSS 4 et daisyUI 5 avec le thème `sandfight` (couleurs de `crates/sf-app/src/theme.rs`, coins carrés, bordures 2 px, ombres dures, police pixel). Pas de composant fait main quand daisyUI en fournit un ; pas de dégradé ni de flou : le site reste pixelisé comme le jeu.
- Icônes : `@lucide/svelte` uniquement.
- Textes de l'interface en français.

## Agents

- La session principale (Opus 5.6) joue le chef : plans, briefs, revues, décisions. Elle n'écrit pas de code produit.
- `commit` (Sonnet 5.6) : implémente un brief, lance les commandes, committe dans une branche ou un worktree. Ne pousse jamais.
- `explorateur` (Haiku, lecture seule) : lectures et recherches factuelles, et lecture de toutes les captures d'écran (Playwright, tests visuels, images fournies). La session principale ne lit pas elle-même les captures : elle les confie à l'explorateur avec des questions précises.

## Commentaires

Le code doit être auto-explicatif grâce au nommage, à la structure et à l'organisation.

Interdit dans le code, les tests, les scripts et les fichiers de configuration :

- tout commentaire (`//`, `/* */`, `/** */`, `///`, `<!-- -->`, `#`, commentaires CSS) expliquant ce que fait le code, pourquoi il le fait ou documentant une implémentation ;
- le code commenté ;
- les marqueurs `TODO` et `FIXME`.

Exceptions : les directives strictement nécessaires au fonctionnement d'un outil, par exemple `eslint-disable`, `@ts-expect-error`, `svelte-ignore` ou `prettier-ignore`.

- Ne pas supprimer une directive d'outil existante lorsqu'elle est réellement nécessaire.
- N'ajouter une directive qu'en dernier recours, lorsque l'erreur ne peut pas être corrigée proprement.

Les explications destinées aux développeurs vont dans la réponse, la documentation dédiée ou le message de commit, jamais dans le code.

## Textes et caractères

Utiliser uniquement des caractères ASCII dans le code, les textes de l'interface et les fichiers de configuration, à l'exception des accents français usuels :

`é è ê ë à â ä ù û ü î ï ô ö ç` et leurs équivalents majuscules.

Ne jamais utiliser directement de caractères Unicode décoratifs, typographiques ou graphiques : tirets cadratins et demi-cadratins, guillemets typographiques, flèches, puces Unicode, symboles décoratifs, emojis, espaces typographiques et tout autre caractère Unicode non nécessaire.

- Lorsqu'un symbole non français est réellement nécessaire dans l'interface, utiliser son entité HTML : `&copy;`, `&middot;`, `&nbsp;`.
- Ne pas utiliser d'entité HTML pour contourner la règle lorsqu'un caractère ASCII suffit.
- Pour les icônes d'interface, utiliser exclusivement les icônes Lucide déjà disponibles dans le projet. Ne jamais remplacer une icône Lucide par un caractère Unicode, un emoji ou un symbole textuel.

Cette règle concerne les fichiers créés ou modifiés par l'agent. Ne pas modifier inutilement des fichiers générés, vendor ou externes uniquement pour corriger leur encodage.
