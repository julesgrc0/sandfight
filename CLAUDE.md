# SAND FIGHT

## Déroulement d'une demande

À chaque demande de l'utilisateur qui change le projet, la session principale joue le chef et suit ces étapes, sans attendre d'accord entre elles. Une simple question reçoit une réponse, sans plan.

1. **Analyser** : confier la lecture du code, les recherches et les captures d'écran à des agents `explorateur`, avec des questions précises.
2. **Planifier** : écrire tout de suite un plan avec la compétence `superpowers:writing-plans`, dans `.superpowers/plans/`. Ne demander une précision que si la réponse change ce qui sera construit et que ni la demande ni le code ne la donnent.
3. **Réaliser** : exécuter le plan avec la compétence `superpowers:subagent-driven-development` ; des agents `commit` écrivent le code, lancent les commandes et committent.
4. **Relire** : une fois le plan terminé, le chef relit lui-même le diff, en entier ou au moins ses parties critiques, et fait corriger les défauts par un agent `commit`. `cargo xtask ci` doit être vert.
5. **Livrer** : dans une session cloud (`CLAUDE_CODE_REMOTE` vaut `true`), le chef pousse la branche et crée la pull request sans demander, ou met à jour celle qui est déjà ouverte pour cette branche. Ailleurs, il laisse la branche locale et le dit. Il ne fusionne jamais.

Jeu d'artillerie 2 à 8 joueurs sur un terrain de sable destructible (Rust + raylib), jouable en natif, dans le navigateur (wasm32-unknown-emscripten) et en ligne en pair à pair (WebRTC).

## Structure

- `crates/` : workspace cargo. `sf-core` et `sf-sim` (simulation déterministe), `sf-profile` (points de mesure du profileur), `sf-game` (règles), `sf-net`, `sf-session`, `sf-signal` (réseau et signalisation), `sf-bluetooth` (radio BLE de bureau et d'iOS), `sf-assets` (sprites, police, sons, icônes Lucide), `sf-mobile` (points d'entrée Android, bibliothèque, et iOS, exécutable), `sf-app` (application raylib ; `crates/sf-app/js/sf_net.js` est la bibliothèque JS emscripten de la version web).
- `tools/` : outillage, `tools/xtask` (`cargo xtask ci | test | resident | slot | web | bench-dev | net-stress | perf | profile | sheets | site | package | mobile`), `tools/sf-stress` (scénarios de charge sans fenêtre, lus par `perf check`), `tools/sf-fuzz` (fuzzer par mutation des entrées non fiables).
- `web/` : site SvelteKit (landing page, jeu plein écran sur `/play`, scripts d'installation `/sh` et `/ps.txt`).
- `docs/` : ARCHITECTURE (mécanismes et graphes d'état), PERF (rapport et objectifs), ASSETS, research.
- Les plans, briefs et rapports de travail vont dans `.superpowers/` (non versionné) et ne sont jamais committés.

## Commandes

- Rust : `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask test`, `cargo xtask ci`.
- Tests : `cargo xtask test` ne relance que les tests qu'une modification peut toucher ; `--quick` saute ceux de plus d'une seconde pendant l'écriture ; `--no-cache` relance tout. Avant un commit : `cargo xtask ci`, qui lance tous les tests concernés, lents compris. Un nouveau test d'intégration est un module de `tests/suite/` de sa crate, jamais un fichier à côté.
- Résident : après une commande `test` ou `ci`, un processus vérifie chaque enregistrement en arrière-plan et la commande suivante lit son verdict. Modifier, puis lancer la commande à part : elle répond alors tout de suite. `cargo xtask resident status | stop` ; `SANDFIGHT_RESIDENT=non` s'en passe.
- Espaces de travail : `cargo xtask slot open <branche> [base]` ouvre la branche dans un worktree permanent, qui garde son `target` d'une branche à l'autre (un emplacement neuf reçoit une copie liée du `target` le plus proche), et affiche son chemin ; `slot close <branche>` le libère, `slot refresh` place les emplacements libres sur `origin/main` et les compile, `slot list` les montre.
- CI GitHub : une pull request ne lance que Linux et le web. Une étiquette `linux`, `windows`, `macos`, `android` ou `ios` y lance un passage de ce système : en poser une quand le changement le touche. Sur main, tous les systèmes passent tant que le dépôt est public.
- Web : `cargo xtask web --release` (sortie `target/web-dist` : sandfight.js et sandfight.wasm ; échoue si la taille gzip dépasse de plus de 1 % le budget de `docs/perf-budgets.json`), test manuel via `cargo xtask site` puis `bun run preview` dans `web/`.
- Développement web : `cargo xtask web --watch` sert la page de jeu et reconstruit le wasm à chaque modification de `crates/`.
- Mesures : `cargo xtask profile record [--web] [--net <réseau>]` enregistre une partie de bots, `profile report | frame | diff | view <fichier>` la lit, `cargo xtask net-stress [--real]` essaie le jeu en ligne sous huit conditions réseau, `cargo xtask bench-dev` mesure les boucles de développement. `cargo xtask perf check` (valgrind requis) compare les instructions de la simulation à `docs/perf-budgets.json` et échoue si l'une dépasse son budget de plus de 2 % ; `--update` réécrit les budgets, à committer avec le changement qui les justifie. Détails dans la compétence `sandfight-perf`.
- Fuzzing : `cargo run --profile fuzz -p sf-fuzz -- [--target <nom>] [--seconds <n>] [--seed <n>] [--replay <fichier>]` ; les échecs sont écrits dans `target/fuzz/<cible>/`. Détails dans la compétence `sandfight-build`.
- Site : toujours `bun` (jamais npm, pnpm ou yarn) dans `web/` : `bun install`, `bun run dev`, `bun run check`, `bun run build`, `bun run verify` (contrôle dans l'état de la CI, sans `static/game/` ; inclus dans `cargo xtask ci`). `cargo xtask site --release` construit le wasm, le copie dans `web/static/game/` et construit le site.

## Site web

- SvelteKit avec `adapter-static`, Svelte 5 (runes uniquement : `$state`, `$derived`, `$effect`, `$props`), TypeScript strict.
- Style : Tailwind CSS 4 et daisyUI 5 avec le thème `sandfight` (couleurs de `crates/sf-app/src/theme.rs`, coins carrés, bordures 2 px, ombres dures, police pixel). Pas de composant fait main quand daisyUI en fournit un ; pas de dégradé ni de flou : le site reste pixelisé comme le jeu.
- Icônes : `@lucide/svelte` uniquement.
- Téléchargements : `web/release-plugin.ts` fournit le module virtuel `virtual:release`, lu une fois à la construction ; la seule variable du site est `PUBLIC_GITHUB_REPO` (`GITHUB_TOKEN` facultatif), aucune variable privée.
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
