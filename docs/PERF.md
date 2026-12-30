# Performances

Cibles, dernières mesures, leçons et marche à suivre. L'historique des essais est dans git. Une mesure garde la date et la machine de son relevé ; une nouvelle mesure remplace la ligne correspondante.

## Méthode

Machines : "M4" est un Apple M4 (release, natif ; Chromium headless en rendu logiciel SwiftShader, 1280x720, pour le web). "VM" est une machine virtuelle Linux à 4 coeurs, non comparable à l'M4. Graine 1 pour les scénarios de stress, graine 7 pour les parties de bots et la partie web `?stress`.

- `cargo run --release -p sf-stress` : scénarios de la simulation, tailles Moyenne et Immense (`--size`, `--scenario`, `--ticks`, `--repeat`, `--json`).
- `cargo xtask perf check` : instructions de la simulation (valgrind, Linux), comparées à `docs/perf-budgets.json`.
- `cargo xtask profile record [--web] [--net <réseau>]`, puis `profile report | frame | diff | view` : où passe le temps d'une partie de bots.
- `cargo xtask net-stress --real --repeat 4` : délais, blocages et débit sous huit conditions réseau, sur le modèle en mémoire et sur la vraie pile WebRTC.
- `cargo xtask site --release`, puis dans `web/` : `E2E_URL=<adresse> bun run test:draws` compte les appels WebGL de chaque image ; `bun run compare:images <site A> <site B>` compare deux `web/build` pixel par pixel. Vérifier que la taille de `/game/sandfight.wasm` servie est celle du dossier construit.
- Natif, à lancer par l'utilisateur (ouvre une fenêtre) : `cargo run --release -p sf-app -- --bench-graphics 20` écrit `bench-graphics.json` (appels de dessin par catégorie, changements de texture, flushs estimés) ; mêmes compteurs dans l'overlay F3.

Règles :

- Machine au repos : `cargo xtask resident stop`, aucune compilation en cours.
- Ancien et nouveau binaire alternés, plusieurs passages, minimum ou médiane ; mêmes graines, mêmes sommes de contrôle.
- Un changement dont le gain n'est pas mesuré est retiré.

## Simulation

M4, 4 joueurs de 4 unités, 3 répétitions, ticks de simulation seuls ; relevé antérieur aux cellules au repos sautées, sans date dans l'ancien rapport. Ms par tick.

| Scénario | Carte | Ticks | Moy. | p95 | p99 | Max | Cellules bougées max | Snapshot | Somme |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| explosions | Moyenne | 1200 | 0,063 | 0,091 | 0,100 | 0,450 | 1 441 | 432 612 o / 0,57 ms | 0,21 ms |
| déluge | Moyenne | 1200 | 0,177 | 0,943 | 1,182 | 1,502 | 54 448 | 757 490 o / 0,65 ms | 0,21 ms |
| réactions | Moyenne | 1200 | 0,042 | 0,086 | 0,099 | 0,703 | 1 244 | 540 863 o / 0,58 ms | 0,21 ms |
| avions | Moyenne | 1800 | 0,034 | 0,047 | 0,066 | 0,701 | 1 734 | 523 061 o / 0,59 ms | 0,21 ms |
| partie de bots | Moyenne | 20000 | 0,028 | 0,043 | 0,065 | 0,702 | 3 042 | 546 264 o / 0,60 ms | 0,21 ms |
| tout | Moyenne | 1200 | 0,437 | 0,913 | 1,142 | 1,408 | 47 191 | 532 771 o / 0,60 ms | 0,21 ms |
| explosions | Immense | 1200 | 0,073 | 0,152 | 0,191 | 1,782 | 4 881 | 2 220 960 o / 2,52 ms | 0,85 ms |
| déluge | Immense | 1200 | 1,015 | 4,046 | 4,448 | 5,658 | 202 604 | 3 250 739 o / 2,63 ms | 0,85 ms |
| réactions | Immense | 1200 | 0,058 | 0,105 | 0,117 | 1,745 | 1 798 | 2 349 907 o / 2,40 ms | 0,85 ms |
| avions | Immense | 1800 | 0,040 | 0,053 | 0,070 | 1,786 | 4 254 | 2 331 954 o / 2,44 ms | 0,85 ms |
| partie de bots | Immense | 20000 | 0,028 | 0,035 | 0,040 | 1,848 | 335 | 2 327 490 o / 2,73 ms | 0,85 ms |
| tout | Immense | 1200 | 1,657 | 4,295 | 8,035 | 10,753 | 199 755 | 2 958 721 o / 2,57 ms | 0,85 ms |

- Hors eau, un tick coûte moins de 0,2 ms en moyenne, même sur Immense. Le déluge est le seul scénario près du budget (p99 4,4 ms sur Immense, 8,0 ms avec tout le reste).

Changements ultérieurs, VM, ancien et nouveau binaire alternés, meilleur des passages, mêmes sommes de contrôle (les lignes M4 ci-dessus restent à refaire) :

- Cellules au repos sautées (ancien a2f633a, 3 passages) : tick moyen -31 à -55 % sur Moyenne, -30 à -59 % sur Immense ; `step_idle_640x360` 3,77 -> 0,46 us, `cluster_analysis_r16` 44 -> 17 us, `explode_r16` 84 -> 41 us. Les feuilles du quadtree se lisent par rangées de 64 bits.
- Pic de placement : pire tick de "tout" 117,9 -> 2,6 ms (Moyenne) et 247,6 -> 8,0 ms (Immense), le relief n'étant plus recalculé par position candidate. Somme de contrôle lue 8 octets à la fois : `checksum_640x360` 455 -> 121 us, 2,56 -> 1,19 ms sur Immense. Une unité immobile ne marque plus son rectangle sale (0,002 rectangle sale par tick en partie calme).
- Quadtree (2026-12-29, criterion, 3 passages alternés, minimums, machine partagée) : seuls les noeuds inutiles sont retirés et le calcul s'arrête plus tôt quand rien ne peut tomber ; les allocations par appel existent toujours. `cluster_analysis_r16` 5,88 -> 5,73 us, `explode_r16` 28,07 -> 28,30 us : dans le bruit. Une explosion coûte environ 28 us, l'analyse un peu moins de 6.

## Réseau

Relevé sur M4 (macOS, natif, release) le 2026-12-30 : un hôte et trois clients, une commande datée toutes les 10 images, quatre passages de 50 s par ligne, vraie pile WebRTC (le modèle en mémoire diffère de 0,8 point au plus sur la part bloquée). Profils décrits dans `docs/ARCHITECTURE.md`, "Réseau d'essai". "Bloqué" : part du temps où un client attend au moins 50 ms. "Retard max" : ticks de retard d'un client sur l'hôte. "Reprise" : rattrapage après une coupure. "Vu par les autres" : médiane / p95 / max entre une commande et son application chez les autres joueurs.

| Profil | Bloqué | Plus long | Retard max | Reprise | Vu par les autres | Paquets/s | Octets/s |
| --- | --- | --- | --- | --- | --- | --- | --- |
| local | 0,1 % | 56 ms | 17 | - | 87 / 118 / 150 ms | 131 | 18427 |
| bon | 0,3 % | 119 ms | 22 | - | 181 / 206 / 267 ms | 132 | 18801 |
| moyen | 0,5 % | 137 ms | 24 | - | 193 / 239 / 289 ms | 141 | 19607 |
| mauvais | 2,0 % | 564 ms | 46 | - | 415 / 500 / 567 ms | 199 | 25606 |
| un-lent | 0,9 % | 329 ms | 32 | - | 264 / 366 / 419 ms | 153 | 20993 |
| rafales | 2,5 % | 1160 ms | 60 | - | 198 / 472 / 1371 ms | 134 | 18842 |
| coupure | 2,8 % | 3136 ms | 198 | 1934 ms | 184 / 1685 / 3900 ms | 130 | 18504 |
| arrivee | 4,5 % | 7010 ms | 424 | 3868 ms | 182 / 219 / 568 ms | 129 | 18468 |

- Le joueur actif n'attend personne : sa commande agit dans l'image où il la donne, sur les huit profils (délai 0, aucune commande sans effet après 6 s). Avec le protocole 11, elle attendait l'accord de l'hôte : 133 ms sur `bon`, 1,4 s en moyenne sur `mauvais`.
- La partie passe par un canal sans retransmission et chaque message répète ce qui n'est pas confirmé : bloqué 1,9 à 2,0 % au lieu de 72,5 % sur `mauvais`, 0,5 à 0,6 % au lieu de 20,3 % sur `moyen`. L'hôte échange 129 à 199 paquets/s au lieu de 345 à 428.
- Signatures (sceaux et votes) : avant et après sur la même machine le même jour, le débit monte de 24 à 37 % (13,5 à 20,6 Ko/s avant, 18,4 à 25,6 après) à paquets/s égaux, et la part bloquée bouge de 0,5 point au plus.
- `arrivee` sur la vraie pile a deux issues, plus long 6,1 à 6,4 s ou 7,0 s. En six passages alternés, 7,0 s n'est sorti qu'avec les signatures (trois fois sur six, jamais sans) ; le modèle en mémoire donne 7,0 s dans les deux cas. Sur `rafales`, le modèle seul passe de 1,4 à 3,2 s de plus long blocage avec le journal scellé ; la vraie pile reste vers 1 s.

## Rendu

### Appels de dessin web

`bun run test:draws` joue six scènes dans Chromium sans écran, horloge simulée ; moyenne / maximum par image. "Avant" est main à a2f633a. VM.

| Scène | Draw calls avant | Draw calls après | Changements de texture après |
| --- | --- | --- | --- |
| menus | 56,1 / 84 | 3,0 / 3 | 4,0 / 4 |
| réglages | 103,3 / 114 | 3,0 / 3 | 4,0 / 4 |
| partie de 4 bots | 195,8 / 213 | 5,0 / 5 | 7,2 / 134 |
| tour d'un joueur, visée et inventaire | 69,4 / 75 | 5,1 / 8 | 8,0 / 22 |
| séparation temporelle | 75,8 / 82 | 7,6 / 9 | 11,9 / 23 |
| partie sur téléphone | 109,4 / 122 | 5,0 / 5 | 7,0 / 7 |

- Sprites, icônes, lettres et rectangles viennent d'une page de textures de 2048x512 et partent en un lot. Il reste la texture du monde, les cibles de rendu et les lumières. Raylib lie la texture à chaque rectangle envoyé : la pointe de 134 changements est la première image d'une partie.
- 50 captures sur 50 identiques au pixel entre les deux versions. Le nombre de dessins est déjà bas : la CI échoue au-delà de 5 draw calls par image dans les menus, 10 en moyenne ou 15 au plus en partie.

### Réglages graphiques

Seuls le rendu et la cadence varient ; la simulation reste à 60 ticks/s.

| Option | Économie | Équilibré (défaut) | Qualité | Ultra |
| --- | --- | --- | --- | --- |
| Limite d'images (natif / web) | 30 / 30 | 60 / Écran | 120 / Écran | Illimitée / Écran |
| Interpolation | non | non | oui | oui |
| Particules (par explosion, plafond) | aucune | 12, 200 | 32, 600 | 80, 2000 |
| Éclairage des explosions | non | non | non | oui |
| Terrain | 30 Hz | chaque image | chaque image | chaque image |

Mesures du 2026-12-15, M4, `--bench-graphics 20` (natif, release, fenêtre 1280x720 Retina, 4 bots moyens sur Immense, graine 7, 1 s d'échauffement exclue puis 20 s par ligne), après le ressort de suivi de la caméra. Mode libre : limite illimitée, sans synchro verticale. Mode limite : limite du préréglage, sans synchro verticale.

| Préréglage | Libre : image moy. (ms) | Libre : p99 / max (ms) | Limite : images/s | Limite : image moy. (ms) | Simulation (ms/tick) | Particules max |
| --- | --- | --- | --- | --- | --- | --- |
| Économie | 0,72 | 2,58 / 5,61 | 29,2 | 34,2 | 0,03 | 0 |
| Équilibré | 0,65 | 1,71 / 5,17 | 57,0 | 17,5 | 0,03 | 60 |
| Qualité | 0,66 | 1,67 / 2,77 | 110,0 | 9,1 | 0,04 | 160 |
| Ultra (avec lumière) | 1,17 | 2,89 / 6,43 | 916 | 1,09 | 0,02 | 400 |

- Coût de chaque option depuis Équilibré en mode libre (base 0,62 ms) : interpolation 0,67 ; sans particules 0,68 ; sans animations 0,66 ; terrain à 30 Hz 0,66 ; lumière des explosions 1,19 ms (+0,57). Seule la lumière coûte : elle est réservée à Ultra. Le gain d'Économie vient de la limite à 30 images/s.

### Autres mesures de rendu

- Les textes du HUD n'allouent plus à chaque image (tampons fixes, 2026-12-29) ; aucune mesure en ms.
- Ombre dégradée des grottes (2026-12-29, `cave_wall_cost_on_a_huge_map`, 1280x648, release avec assertions, machine partagée) : peinture d'une carte Immense de 2,49 à 3,19 ms (sans ombre : 1,34 ms) ; l'ombre seule passe de 1,15 à 1,85 ms.
- Pilule temporelle : `freeze` sans clone de la partie gagne 6 % au minimum (12,9 -> 12,2 ms), moins de 20 % : essai abandonné ; le temps part dans la sauvegarde, la compression LZ4 et la somme de contrôle.
- Le terrain n'est plus peint deux fois au départ d'une partie (2026-12-29) : un test compte les peintures entières (une, contre deux avant). Aucune mesure en ms, la fenêtre étant interdite : les 4 à 7 ms natifs et 9 à 12 ms web de la seconde peinture sont des mesures anciennes, à refaire.
- Synthèse d'un son : 0,9 ms au plus en natif (2026-12-29, 44 sons, sans fenêtre, release, meilleur de 7 ; le plus long est `ExplosionLarge`). L'ancien texte donnait 85 à 93 ms sur le web pour tous les sons décodés d'un coup dans une image ; les deux mesures ne sont pas comparables.

## Boucles de développement

VM, rien d'autre lancé, compilation comprise ; "Avant" est main à ab26746, médiane de 3 passages alternés.

| Situation | Avant | De l'enregistrement au verdict | De la commande au verdict | Commande |
| --- | --- | --- | --- | --- |
| `sf-app` modifiée, tous les tests touchés | 9,9 s | 2,5 s | 0,07 s | `cargo xtask test` |
| `sf-sim` modifiée, tests rapides | 15,2 s | 12,5 s | 0,07 s | `cargo xtask test --quick` |
| `sf-game` modifiée, tests rapides | 20,0 s | 11,7 s | 0,07 s | `cargo xtask test --quick` |
| `sf-game` modifiée, tous les tests | 51,1 s | 31,5 s | 0,07 s | `cargo xtask test` |
| rien de modifié | 1,7 s | 0,07 s | 0,07 s | `cargo xtask test` |
| suite complète, déjà compilée | 43,2 s | 39,6 s | - | `cargo xtask test --no-cache` |
| CI locale, `sf-app` modifiée | 14,4 s | 5,4 s | 0,07 s | `cargo xtask ci` |
| espace de travail neuf, compilé et vérifié | 124 s | 0,8 s | - | `cargo xtask slot open <branche>` puis `cargo xtask test` |
| espace de travail déjà préparé | 0,2 s | 0,09 s | - | `cargo xtask slot open <branche>` |
| quatre agents à la fois, quatre espaces | 58 s | 31 s | 0,16 s | `cargo xtask test`, `--quick` pour `sf-game` et `sf-sim` |
| version web, `sf-app` modifiée | 3,3 s | 2,9 s | - | `cargo xtask web` |

- Le second temps suppose que le résident a eu le premier pour travailler : modifier, puis lancer la commande à part. `cargo xtask web --watch` : 4,9 s entre le fichier enregistré et la page rechargée.

## Intégration continue

GitHub, dépôt public, Linux à 4 coeurs, caches chauds ; "Avant" : ab26746, médiane de 3 passages.

| Contrôle | Avant | Après |
| --- | --- | --- |
| `linux`, pull request | 257 s | 52 et 62 s |
| `linux`, main | 257 s | environ 150 s, tous les tests relancés |
| jeu web et page de jeu | 217 s | 142 et 174 s, ou 8 s quand rien d'utile au web n'a changé |
| Windows / macOS | 469 / 457 s | 332 / 207 s |

- Une pull request reprend le dossier de compilation et les verdicts du dernier passage de main. Caches froids : `linux` 310 s, web 165 à 270 s.

## Taille du bundle web

Machine : M4, 2026-12-29. Taille : sandfight.js et sandfight.wasm en gzip (`cargo xtask web --release`). Ticks : sf-stress construit en wasm avec le profil web, `node sf-stress.js --size moyenne --json`, base et nouveau alternés, 5 passages, minimum par scénario, somme des 6 scénarios. Carte Immense : durée totale de `node sf-stress.js --size immense --scenario partie --ticks 1`, 7 passages alternés, minimum. Sommes de contrôle de la simulation identiques avant et après chaque étape.

| Variante | gzip | Ticks wasm | Carte Immense |
| --- | --- | --- | --- |
| départ | 930 004 | référence | 705 ms |
| lto = "fat" seul | 888 342 | -0,8 % | non mesurée |
| fat, sf-app et raylib en "z", sf-game en 2 | 836 954 | -1,0 % | non mesurée |
| idem, lien -Oz et -sFILESYSTEM=0 (étape 1) | 831 823 | -0,35 % | 722 ms |
| une seule routine de tri pour les chemins froids (étape 2) | 807 062 | 0,0 % | 725 ms |
| chemins locaux remappés (étape 3) | 807 039 | 0,0 % | 725 ms |
| lecteur de décimaux simple pour les sons, sans dec2flt (étape 5) | 791 862 | voir ci-dessous | voir ci-dessous |
| version retenue | 793 514 | -0,1 % (0,8037 contre 0,8048 ms, minimum de 3) | 692 ms contre 657 ms pour la base (+5 %, minimum de 5, même série) |

- Écartés : sf-game en "s" (793 916, mais carte Immense 634 -> 902 ms et partie +8 %) ; seuil d'inlining global à 40, 20 ou 5 (806 706 à 787 735, mais ticks +9 à +17 %) ; serde et compagnie en "s" (+0,2 %) ; emmalloc (gain 0,1 %).
- Les tris : chaque `sort_by_key` sur un type différent recopiait l'algorithme de la bibliothèque standard. `sf_core::sort_by_rank` trie un `Vec<([i64; 4], u32)>` avec une fonction non générique, donc en une seule copie ; la position de départ rend le résultat identique à un tri stable. Gain : 24 761 octets en gzip.
- Les chemins du dossier personnel, de `CARGO_HOME`, de `RUSTUP_HOME` et du dépôt sont remplacés par `home`, `cargo`, `rustup` et `sandfight` (`--remap-path-prefix`) : le bundle ne publie plus le nom de la machine, et `cargo xtask web --release` le vérifie.
- Image de `partie` Moyenne dans Chromium, 3 passages alternés (`cargo xtask profile record --web --size moyenne --seconds 12`), avant contre après : moyenne par image 0,36 à 0,37 ms (minimum 0,36, moyenne 0,37) -> 0,39 ms (minimum 0,39, moyenne 0,39) ; image 1 : 18,1 à 18,3 ms (minimum 18,14, moyenne 18,26) -> 15,0 à 15,3 ms (minimum 14,99, moyenne 15,17), la première image ne joue plus les sons.
- Le parseur de flottants (dec2flt) a disparu du wasm ; le formateur flt2dec reste, retenu par un `<f32 as Debug>::fmt` que la table des fonctions appelle sans appelant direct, et que le remplacement des `{:.N}` de ui.rs, stats.rs et launch_log.rs n'a pas retiré (changement abandonné).
- Dernier relevé, après `cargo xtask site --release` : 793 514 octets en gzip, 1 783 487 octets de wasm.

## Instructions de la simulation

`cargo xtask perf check` compte sous cachegrind les instructions de `sf-stress` (release, non incrémental, carte Moyenne, graine 1) : `preparation` (carte, départ d'une partie de bots, premier tick), puis 240 ticks par scénario. `GLIBC_TUNABLES` retire les variantes AVX-512, AVX2, ERMS, FSRM et BMI2 de la glibc. Échec au-delà de 2 % d'un budget ; `--update` réécrit `docs/perf-budgets.json`, à committer avec le changement. Écart entre passages : au plus 0,03 %. Durée : 28 s à chaud, 99 s à froid. La même commande vérifie la taille gzip quand `target/web-dist` existe.

| Compte | Budget (instructions) |
| --- | --- |
| preparation | 702 243 633 |
| explosions | 541 931 996 |
| deluge | 2 743 808 979 |
| reactions | 57 731 518 |
| avions | 98 975 207 |
| partie | 41 628 342 |
| tout | 3 309 901 113 |

## Objectifs

Budgets natifs sur la machine de référence ; les budgets web sont le double.

| Scénario | Budget | Dernière mesure | État |
| --- | --- | --- | --- |
| explosions, réactions, avions, partie de bots | p99 < 0,5 ms par tick | 0,10 à 0,19 ms | tenu |
| déluge Moyenne | p99 < 2 ms | 1,18 ms | tenu |
| déluge Immense | p99 < 3 ms, max < 6 ms | 2,16 à 2,26 / 2,98 à 3,08 ms (M4, 2026-12-29, 5 passages) | tenu |
| tout Immense | p99 < 5 ms, max < 8 ms | 2,27 à 2,35 / 2,75 à 2,83 ms (M4, 2026-12-29, 5 passages) | tenu |
| snapshot Immense (hors tick) | < 1,5 ms | 1,20 ms en criterion (2,42 avant), 1,23 ms avec `sf-stress` (2,75 avant) ; 1,29 ms en wasm sous Node (3,3 avant) (M4, 2026-12-29) | tenu |
| somme de contrôle Immense | < 0,5 ms | 0,47 à 0,57 ms, médiane 0,49 à 0,51 ; 0,47 ms en criterion (M4, 2026-12-29) | tenu, à la limite |
| image de rendu (natif, Équilibré) | < 8 ms | 0,65 ms en mode libre (2026-12-15) | tenu |
| réseau 150 ms, 5 % de perte | arrêts < 20 %, plus longue attente < 500 ms | 1,9 %, 550 ms (M4, modèle en mémoire, 2026-12-29) | attente au-dessus |
| réseau, toutes lignes | aucune désynchronisation, aucune commande sans effet après 6 s, 150 paquets/s au plus sur `bon` | 0, 0, 133 | tenu |
| draw calls web, menus et réglages | 5 / 5 par image (CI) | 3,0 / 3 | tenu |
| draw calls web, en partie | 10 / 15 par image (CI) | 5,0 à 7,6 / 5 à 9 | tenu |
| bots | aucun appel > 5 ms, réflexion <= 90 ticks | 3,4 ms, 63 ticks | tenu |
| bundle web, gzip | 794 000 octets (`docs/perf-budgets.json`, +1 % toléré) | 793 514 octets | tenu |

Pistes restantes, par gain estimé :

1. Snapshot Immense, tenu : `Game::save` passe de 2,42 à 1,20 ms (criterion `save_huge`, partie après 600 ticks) et `Game::load` de 3,82 à 2,98 ms. Gains : octets de la carte de départ et de l'état figé écrits en bloc (-11 % sur save, -20 % sur load) ; plages écrites depuis la tranche de cellules (-44 %). Le monde (970 579 octets) figure deux fois dans la sauvegarde (1 934 246 octets) : la seconde copie est la carte de départ, relue à chaque nouvelle manche. Restent la lecture des plages au chargement (`read_runs`) et la somme de contrôle (0,47 ms, à la limite de son budget : la calculer par chunk modifié si elle dépasse). En ligne, le snapshot n'est produit que pour une réparation.
2. Sons sur le web : 85 à 93 ms dans une seule image dans l'ancien texte ; la synthèse natif est à 0,9 ms au plus. Les deux mesures ne sont pas comparables : rien n'est conclu.

## Leçons

- Une machine chargée fausse les mesures : passages alternés, minimums, et ignorer les rafales aberrantes.
- Un banc qui n'exerce pas le chemin modifié ne prouve rien (le banc d'explosion du quadtree tombe dans un terrain ancré où la sortie anticipée n'est pas exercée).
- Mesurer les variantes de compilation du bundle avec les sommes de contrôle natif contre wasm : une somme différente est un défaut de déterminisme.
