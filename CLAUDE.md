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

| Dossier | Contenu |
| --- | --- |
| `crates/` | `sf-core`, `sf-sim`, `sf-game` (simulation et règles), `sf-net`, `sf-session`, `sf-signal`, `sf-bluetooth`, `sf-assets`, `sf-lang`, `sf-profile`, `sf-app`, `sf-mobile` |
| `tools/` | `xtask` (`cargo xtask`), `sf-stress` (charge), `sf-fuzz` (fuzzer) |
| `web/` | site SvelteKit, jeu sur `/play` |
| `docs/` | ARCHITECTURE, PERF, ASSETS, research |

Les plans, briefs et rapports de travail vont dans `.superpowers/` (non versionné) et ne sont jamais committés.

## Commandes

- Avant un commit : `cargo fmt --all` puis `cargo xtask ci`, vert.
- Pendant l'écriture : `cargo xtask test --quick`, dans une commande à part de la modification (le résident a déjà le verdict).
- Un nouveau test d'intégration est un module de `tests/suite/` de sa crate, jamais un fichier à côté.
- Voir le jeu sans fenêtre : `cargo xtask shots` (compétence `sandfight-visuel`) ; ne jamais lancer le jeu natif depuis un agent.
- CI GitHub : une pull request ne lance que Linux et le web ; poser l'étiquette `linux`, `windows`, `macos`, `android` ou `ios` quand le changement touche ce système.
- Site : toujours `bun` (jamais npm, pnpm ou yarn) dans `web/`.
- Détails : compétences `sandfight-build`, `sandfight-web`, `sandfight-perf`.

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
