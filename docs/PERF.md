# Performances

Cibles, dernière mesure, commandes et leçons. L'historique est dans git ; une nouvelle mesure remplace la ligne, avec sa date et sa machine.

## Mesurer

"M4" : Apple M4 (natif, release ; Chromium sans écran pour le web). "VM" : Linux 4 coeurs, non comparable.

| Commande | Mesure |
| --- | --- |
| `cargo run --release -p sf-stress` | scénarios de simulation (`--size`, `--scenario`, `--ticks`, `--repeat`, `--json`) |
| `cargo xtask perf check` | instructions de la simulation (valgrind) et taille web, contre `docs/perf-budgets.json` |
| `cargo xtask profile record [--web] [--net <réseau>]` | où passe le temps d'une partie de bots |
| `cargo xtask net-stress --real --repeat 4` | délais, blocages et débit sous huit profils réseau |
| `bun run test:draws`, `bun run compare:images <A> <B>` | appels WebGL par image ; deux sites pixel à pixel (dans `web/`) |
| `cargo run --release -p sf-app -- --bench-graphics 20` | rendu natif : ouvre une fenêtre, à lancer par l'utilisateur seulement |

- Machine au repos (`cargo xtask resident stop`), ancien et nouveau binaire alternés, mêmes graines, minimum ou médiane.
- Un changement dont le gain n'est pas mesuré est retiré.

## Objectifs

Budgets natifs sur la machine de référence ; les budgets web sont le double.

| Scénario | Budget | Dernière mesure | État |
| --- | --- | --- | --- |
| explosions, réactions, avions, partie de bots | p99 < 0,5 ms par tick | 0,10 à 0,19 ms (M4) | tenu |
| déluge Moyenne | p99 < 2 ms | 1,18 ms (M4) | tenu |
| déluge Immense | p99 < 3 ms, max < 6 ms | 2,16 à 2,26 / 2,98 à 3,08 ms (M4, 2026-12-29) | tenu |
| tout Immense | p99 < 5 ms, max < 8 ms | 2,27 à 2,35 / 2,75 à 2,83 ms (M4, 2026-12-29) | tenu |
| snapshot Immense (hors tick) | < 1,5 ms | 1,20 ms natif, 1,29 ms wasm (M4, 2026-12-29) | tenu |
| somme de contrôle Immense | < 0,5 ms | 0,47 à 0,57 ms (M4, 2026-12-29) | à la limite |
| image de rendu (natif, Équilibré) | < 8 ms | 0,65 ms (M4, 2026-12-15) | tenu |
| réseau 150 ms, 5 % de perte | arrêts < 20 %, attente < 500 ms | 1,9 %, 550 ms (M4, modèle, 2026-12-29) | attente au-dessus |
| réseau, toutes lignes | aucune désynchronisation, 150 paquets/s au plus sur `bon` | 0, 133 | tenu |
| draw calls web, menus | 5 au plus par image (CI) | 3,0 | tenu |
| draw calls web, en partie | 10 en moyenne, 15 au plus (CI) | 5,0 à 7,6 / 5 à 9 | tenu |
| bots | aucun appel > 5 ms, réflexion <= 90 ticks | 3,4 ms, 63 ticks | tenu |
| paquet web, gzip | `web_gzip_bytes` (+1 % toléré) | 834 583 octets pour 838 756 | tenu |

## Réseau

M4, 2026-12-30, un hôte et trois clients, vraie pile WebRTC. "Bloqué" : part du temps où un client attend au moins 50 ms.

| Profil | Bloqué | Plus long | Vu par les autres (médiane / p95 / max) | Octets/s |
| --- | --- | --- | --- | --- |
| local | 0,1 % | 56 ms | 87 / 118 / 150 ms | 18427 |
| bon | 0,3 % | 119 ms | 181 / 206 / 267 ms | 18801 |
| moyen | 0,5 % | 137 ms | 193 / 239 / 289 ms | 19607 |
| mauvais | 2,0 % | 564 ms | 415 / 500 / 567 ms | 25606 |
| un-lent | 0,9 % | 329 ms | 264 / 366 / 419 ms | 20993 |
| rafales | 2,5 % | 1160 ms | 198 / 472 / 1371 ms | 18842 |
| coupure | 2,8 % | 3136 ms | 184 / 1685 / 3900 ms | 18504 |
| arrivee | 4,5 % | 7010 ms | 182 / 219 / 568 ms | 18468 |

- Le joueur actif n'attend personne : sa commande agit dans l'image où il la donne.

## Rendu

Draw calls web, moyenne / maximum par image (VM).

| Scène | Draw calls | Changements de texture |
| --- | --- | --- |
| menus, réglages | 3,0 / 3 | 4,0 / 4 |
| partie de 4 bots | 5,0 / 5 | 7,2 / 134 |
| tour d'un joueur | 5,1 / 8 | 8,0 / 22 |
| séparation temporelle | 7,6 / 9 | 11,9 / 23 |
| téléphone | 5,0 / 5 | 7,0 / 7 |

- Sprites, icônes et lettres viennent d'une seule page de textures et partent en un lot.
- Réglages graphiques (M4, 2026-12-15) : seule la lumière des explosions coûte (+0,57 ms), elle est réservée à Ultra.

## Paquet web

Gzip de `sandfight.js` et `sandfight.wasm` (M4). Sommes de contrôle de la simulation identiques à chaque étape.

| Étape | gzip |
| --- | --- |
| départ (main 597f74f) | 977 225 |
| std recompilée en version compacte, `panic=immediate-abort` | 914 287 |
| `sf-game` compilé pour la taille, mapgen gardé rapide | 834 152 |
| cerveaux des bots embarqués en binaire (`bots.bin`) | 816 724 |
| passes binaryen | 812 769 |
| après fusion des nouveautés de jeu | 834 583 |

- Écartés plus tôt : `sf-game` en `s` (carte Immense 634 -> 902 ms), seuil d'inlining global (ticks +9 à +17 %).
- Écartés aussi : serde en `s` (+0,2 %), emmalloc (-0,1 %).
- Carte Immense : x1,10 à x1,22 en temps face à la std complète, à remesurer sur machine au repos.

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

GitHub, Linux 4 coeurs, caches chauds.

| Contrôle | Durée |
| --- | --- |
| `linux`, pull request | 52 à 62 s |
| `linux`, main | environ 150 s |
| jeu web et page de jeu | 142 à 174 s, 8 s si rien d'utile n'a changé |
| Windows / macOS | 332 / 207 s |

- Caches froids : `linux` 310 s, web 165 à 270 s.

## Leçons

- Une machine chargée fausse les mesures : passages alternés, minimums, rafales aberrantes ignorées.
- Un banc qui n'exerce pas le chemin modifié ne prouve rien (explosion dans un terrain ancré : sortie anticipée jamais prise).
- Une somme de contrôle différente entre natif et wasm est un défaut de déterminisme.
- Les feuilles du quadtree se lisent par rangées de 64 bits ; les cellules au repos se sautent (tick -30 à -59 %, VM).
- Ne pas recalculer le relief par position candidate : le pire tick de placement passait de 118 à 2,6 ms.
- Retirer les noeuds inutiles du quadtree ne change rien de mesurable ; ses allocations par appel restent.
- `freeze` sans clone de la partie : -6 % seulement, abandonné ; le temps part dans la sauvegarde, LZ4 et la somme.
- Un tri par type recopie la bibliothèque standard : `sf_core::sort_by_rank` n'en garde qu'une copie (-25 ko gzip).
- Un `{:.N}` sur `f32` retient le formateur de flottants dans le wasm ; le remplacer n'a pas suffi.
- Nombre de dessins déjà bas : ne pas y chercher de gain.
