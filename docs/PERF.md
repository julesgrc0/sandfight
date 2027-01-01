# Performances

Cibles, dernière mesure, commandes et leçons ; l'historique est dans git.

## Mesurer
Machine au repos, ancien et nouveau binaire alternés ; les commandes sont détaillées dans `sandfight-perf`.

| Commande | Mesure |
| --- | --- |
| `cargo xtask perf check` | instructions de la simulation et taille web (`docs/perf-budgets.json`) |
| `cargo xtask profile record [--web]` | où passe le temps d'une partie de bots |
| `cargo xtask net-stress --real` | délais et blocages sous huit réseaux |

## Objectifs
Budgets natifs sur M4 (les budgets web sont le double) ; dernière mesure du 2026-12-29 ou 30.

| Sujet | Budget | Dernière mesure |
| --- | --- | --- |
| tick courant / Immense chargée | p99 < 0,5 ms / < 5 ms, max < 8 ms | 0,19 ms / 2,35 et 2,83 ms |
| snapshot / somme de contrôle Immense | < 1,5 ms / < 0,5 ms | 1,20 ms / 0,47 à 0,57 ms (à la limite) |
| réseau 150 ms, 5 % de perte | arrêts < 20 %, attente < 500 ms | 1,9 %, 550 ms (au-dessus) |
| draw calls web, menus / partie | 5 / 10 en moyenne, 15 au plus (CI) | 3,0 / 5,0 à 7,6 |
| bots | aucun appel > 5 ms, réflexion <= 90 ticks | 3,4 ms, 63 ticks |

## Paquet web
Gzip de `sandfight.js` et `sandfight.wasm` sur M4.

| Étape | gzip |
| --- | --- |
| départ (main 597f74f) | 977 225 |
| std compacte, `panic=immediate-abort` | 914 287 |
| `sf-game` pour la taille, puis bots en binaire et passes binaryen | 812 769 |
| tout le lot et son contenu (2 engins, forme de carte, 120 niveaux), raylib `-Oz`, sha2 compact, `wasm_order.rs` | 830 751 |
| tutoriel fluide, armes dessinées et panneau de mission (+19 509), visée fine et boutons tactiles (+3 962), poids des engins (+4 638) | 858 860 |
| appui long de la visée fine et son cercle, textes à une seule taille, mots de la manette, aides en jeu en phrases et réglage, dans les 5 langues (+6 105) | 864 965 |
| message de visée fine à l'écart des unités et des engins (+270) | 865 235 |
| toutes les consignes du tutoriel au doigt, boutons sans mot (+4 861) | 870 096 |
| consignes tenues à l'écart des points de vie et des flèches (+1 050) | 871 146 |
| vibrations et leur réglage, cercle de l'appui long centré (+1 104) | 872 250 |

- Budget : 872 250 ; ranger les fonctions retire 27 Ko à lui seul, sans changer une instruction.
- Écartés : `sf-game` en `s` (Immense 634 -> 902 ms), inlining (+9 à +17 %), serde en `s`, emmalloc.
- À remesurer au repos : la carte Immense, x1,10 à x1,22 plus lente qu'avec la std complète.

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
| `linux`, pull request / main | 52 à 62 s / environ 150 s |
| jeu web et page de jeu | 142 à 174 s, 8 s si rien d'utile n'a changé |
| Windows / macOS | 332 / 207 s |

## Leçons
Essais à ne pas refaire.

| Essai | Résultat |
| --- | --- |
| retirer les noeuds inutiles du quadtree | rien de mesurable, les allocations restent |
| `freeze` sans clone de la partie | -6 % : le temps est dans la sauvegarde, LZ4 et la somme |
| un tri par type d'élément | copie la bibliothèque standard : utiliser `sf_core::sort_by_rank` |
| remplacer les `{:.N}` sur `f32` | le formateur de flottants reste dans le wasm |
| banc d'explosion en terrain ancré | n'exerce pas la sortie anticipée : ne prouve rien |
