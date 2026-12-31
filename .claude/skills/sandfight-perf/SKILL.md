---
name: sandfight-perf
description: Mesurer et suivre les performances de Sand Fight (profileur et timeline, bancs criterion, stress réseau, boucles de développement, compteurs F3, docs/PERF.md).
---

# Performances de Sand Fight

Toutes les commandes se lancent depuis la racine du workspace.

- `cargo bench -p sf-sim` lance les bancs criterion.
- Comparer les résultats avec les mesures et les objectifs de docs/PERF.md.
- F3 dans l'application affiche les fps, les ms de simulation par tick, les chunks actifs et les appels de dessin.
- F9, dans le jeu de développement, écrit les dernières secondes dans `target/profils/` : à utiliser juste après une saccade, puis lire le fichier avec le profileur.
- Chaque nouvelle mesure remplace la ligne correspondante de docs/PERF.md, avec sa date et sa machine ; l'historique reste dans git, pas de récit ni de ligne en double. Le fichier reste court (une ligne par leçon).
- Un changement dont le gain n'est pas mesuré est retiré.
- Sur une machine chargée, mesurer en passages alternés de l'ancien et du nouveau binaire, et comparer les minimums.
- Le nombre de dessins est déjà bas (voir les objectifs de docs/PERF.md) : ne pas y chercher de gain.

## Profileur

- `cargo xtask profile record [--scenario <nom>] [--size <taille>] [--seconds <n>] [--seed <n>] [--web] [--net <local|bon|moyen|mauvais>] [--role <hote|invite>] [--preset <economie|equilibre|qualite|ultra>] [--out <fichier>]` joue une partie de bots, enregistre où passe le temps et affiche le rapport. Avec `--web`, le rapport donne aussi le temps du geste à l'image.
- `cargo xtask profile report <fichier> [--span <clé>] [--json]` : le rapport en texte ou en JSON, à lire en premier par un agent.
- `cargo xtask profile frame <fichier> <numéro | pire>` : le détail d'une image.
- `cargo xtask profile diff <avant> <après> [--threshold <pourcentage>]` : ce qui a changé entre deux enregistrements.
- `cargo xtask profile view <fichier> [<autre>] [--no-open]` : la timeline dans le navigateur, pour un humain.
- `cargo xtask profile export <fichier> [--out <fichier.json>]` : un fichier de trace à ouvrir dans Perfetto.

## Coût de la simulation

- `cargo xtask perf check [--update]` compte sous valgrind les instructions de `sf-stress` et les compare à `docs/perf-budgets.json`, ainsi que la taille web si `target/web-dist` existe. Le compte ne dépend pas de la charge de la machine ; la CI le lance dans le job Linux.
- Un dépassement de plus de 2 % échoue ; une baisse de plus de 2 % est seulement signalée. Dans les deux cas, trouver d'où vient l'écart, puis `--update` et committer les budgets avec le changement.
- `cargo run --release -p sf-stress -- [--scenario <nom>] [--size <taille>] [--ticks <n>] [--repeat <n>] [--json]` joue les scénarios seuls. `--json` donne aussi la somme de contrôle : une somme différente entre natif et web est un défaut de déterminisme.
- `cargo run --release -p sf-stress -- duel <bots.json> <rival.json> [--level <niveau>] [--rival <niveau>] [--matches <n>] [--seed <n>] [--size <taille>] [--json]` fait jouer deux fichiers de cerveaux de bots l'un contre l'autre et donne la part de victoires du premier avec sa marge. La référence de l'ancien comportement est `crates/sf-game/tests/data/bots-reference.json`.

## Dessin

- Dans `web/`, sur un site construit et servi : `E2E_URL=<adresse> bun run test:draws` compte les appels de dessin de chaque écran et échoue au-dessus des plafonds.
- `bun run compare:images <site A> <site B>` compare deux dossiers `web/build` pixel par pixel : à lancer après tout changement du rendu qui ne doit rien changer à l'image.

## Réseau et développement

- `cargo xtask net-stress [--profile <nom>] [--real] [--seconds <n>] [--repeat <n>] [--out <dossier>]` joue la même partie en ligne sous huit conditions réseau ; `--real` ajoute la vraie pile WebRTC. La commande échoue si un objectif n'est pas tenu.
- `cargo xtask bench-dev [--write]` mesure les boucles de développement ; `--write` reporte les durées dans le tableau "Boucles de développement" de docs/PERF.md, dont il faut garder l'en-tête et les lignes.

Mesurer avec la machine au repos : lancer `cargo xtask resident stop` et n'avoir aucune compilation en cours.
