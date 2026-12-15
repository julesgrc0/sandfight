# Performances de la simulation

Date : 2026-12-14

Machine : Apple M4 (machine de référence de la section 11 de DESIGN.md), profil bench de cargo (release), exécution native.

Commande : `cargo bench -p sf-sim --bench sim -- --warm-up-time 1 --measurement-time 3`

## Mesures

| Mesure | Médiane | Budget natif (DESIGN.md section 11) | Verdict |
|---|---|---|---|
| step_sand_rain_640x360 (tiers supérieur en chute, pire cas de mouvement) | 997 µs | < 4 ms | respecté, marge x4 |
| step_water_pool_640x360 (bassin qui se vide après retrait du barrage) | 462 µs | < 4 ms | respecté, marge x8 |
| step_busy_480x270 (scène chargée après 100 ticks) | 12 µs | aucun budget dédié | indicatif |
| step_idle_640x360 (terrain au repos) | 1,5 µs | < 0,2 ms | respecté, marge x130 |
| explode_r16 | 9,5 µs | aucun budget dédié | indicatif |
| snapshot_640x360 | 385 µs | aucun budget dédié | indicatif |
| checksum_640x360 | 222 µs | aucun budget dédié | indicatif |

Les budgets web (x2) sont respectés a fortiori. Le budget d'image complète et la mémoire ne sont pas mesurés ici : ils dépendent du rendu et de l'application.

## Remarques

- La scène chargée est presque entièrement au repos après 100 ticks : le sommeil des chunks fonctionne, mais cette mesure ne représente pas un pire cas. Le pire cas est couvert par step_sand_rain_640x360.
- Les mesures de step et d'explosion excluent le clonage du monde (iter_batched).

## Points chauds suspectés

- Parcours des rectangles sales : chaque cellule visitée relit son chunk (`chunks.dirty`) à chaque itération de la boucle de balayage.
- Réveil des chunks à chaque déplacement : `move_cell` recalcule l'intersection et l'union de rectangles pour une zone de 3x3 cellules, puis marque deux cellules pour le rendu.
- Tirage aléatoire : chaque cellule active appelle `hash32` plusieurs fois (côté, dés de réaction).
- Checksum : le hachage d'état traite quatre octets par cellule sans traitement par blocs.
- Snapshot : la compression par plages compare cellule par cellule et pousse les octets un à un.

Aucune optimisation n'a été faite au-delà de l'existant dans cette passe.

## Application

Date : 2026-12-14

Commande : `cargo bench -p sf-sim --bench sim -- step_ --warm-up-time 1 --measurement-time 3`

| Mesure | Valeur | Verdict |
|---|---|---|
| step_sand_rain_640x360 | 1,05 ms | respecté (< 4 ms) |
| step_water_pool_640x360 | 477 µs | respecté (< 4 ms) |
| step_busy_480x270 | 28 µs | indicatif |
| step_idle_640x360 | 4,4 µs | respecté (< 0,2 ms) |
| Taille du wasm web (cargo xtask web --release) | 587415 octets | mesuré |
| M5 : grille Immense entièrement sale, temps d'image | à mesurer manuellement | à mesurer manuellement |

## Combat

Date : 2026-12-15

| Mesure | Valeur | Verdict |
|---|---|---|
| Taille du wasm web (cargo xtask web --release) | 722950 octets | mesuré |
| Simulation d'une partie de 4 bots Moyen sur la carte Grande, 20000 ticks (natif, sans rendu) | 0,016 ms par tick en moyenne, 1,34 ms au pire | indicatif |
| Temps d'image d'un combat de 4 bots sur la carte Grande (rendu compris) | à mesurer manuellement | à mesurer manuellement |

## Bots

Date : 2026-12-15

Commande : `cargo bench -p sf-game --bench bot -- --warm-up-time 1 --measurement-time 3`

| Mesure | Valeur | Verdict |
|---|---|---|
| bot_plan_turn (carte Moyenne chargée, 2x2 unités, Difficile) | 1,10 ms (médiane) | respecté (< 20 ms) |

## Réseau

Date : 2026-12-15

Machine : Apple M4, exécution native, serveur de signalisation sf-signal local sur 127.0.0.1, serveurs ICE vides (candidats hôte uniquement).

Commande : `cargo test -p sf-net --features native-rtc --test rtc_native -- --nocapture --test-threads=1`

| Mesure | Valeur |
|---|---|
| Connexion d'un hôte et de deux joueurs, du lancement des trois transports jusqu'aux trois canaux ouverts | 1,26 s |
| Messages de 1 Mo dans les deux sens sur un canal | transmis intacts |

## Audit 2026-12-15

Machine : Apple M4, exécution native en release, branche perf/audit-1. Aucun code produit modifié : seuls deux exemples de mesure ont été ajoutés (`crates/sf-sim/examples/perf_audit.rs` et `crates/sf-session/examples/perf_audit.rs`).

Commandes :

- `cargo bench -p sf-sim --bench sim -- --warm-up-time 1 --measurement-time 3`
- `cargo bench -p sf-game --bench bot -- --warm-up-time 1 --measurement-time 3`
- `cargo run --release -p sf-sim --example perf_audit`
- `cargo run --release -p sf-session --example perf_audit`
- `cargo xtask web --release`

### Bancs criterion existants

Médiane et intervalle de confiance à 95 % de criterion.

| Banc | Médiane | Intervalle |
|---|---|---|
| step_sand_rain_640x360 | 1,030 ms | 1,029 à 1,031 ms |
| step_water_pool_640x360 | 473 µs | 472,7 à 473,6 µs |
| step_busy_480x270 | 12,35 µs | 12,32 à 12,38 µs |
| step_idle_640x360 | 1,52 µs | 1,51 à 1,52 µs |
| explode_r16 | 9,71 µs | 9,70 à 9,72 µs |
| snapshot_640x360 | 389 µs | 388 à 391 µs |
| checksum_640x360 | 226,5 µs | 226,2 à 226,9 µs |
| bot_plan_turn | 970 µs | 968 à 972 µs |

Aucune dérive par rapport aux mesures du 2026-12-14.

### World::step par taille de carte

120 ticks consécutifs depuis l'état initial, durées en ms. La part de chunks éveillés est la moyenne de `active_chunks()` rapportée au nombre total de chunks de 64x64. Scènes : repos (terrain posé), sable (30 % supérieurs de la surface en sable), liquides (30 % supérieurs : eau à gauche, lave à droite).

| Taille | Scène | Médiane | Moyenne | p99 | Max | Chunks éveillés |
|---|---|---|---|---|---|---|
| Petite 320x180 | repos | 0,001 | 0,001 | 0,001 | 0,002 | 0 % |
| Petite 320x180 | sable | 0,398 | 0,416 | 0,650 | 0,662 | 62 % |
| Petite 320x180 | liquides | 0,436 | 0,435 | 0,465 | 0,465 | 69 % |
| Moyenne 480x270 | repos | 0,001 | 0,001 | 0,001 | 0,001 | 0 % |
| Moyenne 480x270 | sable | 0,509 | 0,510 | 0,526 | 0,538 | 45 % |
| Moyenne 480x270 | liquides | 0,935 | 0,906 | 0,984 | 0,987 | 48 % |
| Grande 640x360 | repos | 0,002 | 0,002 | 0,002 | 0,002 | 0 % |
| Grande 640x360 | sable | 0,911 | 0,910 | 0,935 | 0,952 | 45 % |
| Grande 640x360 | liquides | 1,634 | 1,568 | 1,714 | 1,728 | 47 % |
| Immense 960x540 | repos | 0,003 | 0,003 | 0,003 | 0,003 | 0 % |
| Immense 960x540 | sable | 2,065 | 2,063 | 2,107 | 2,135 | 39 % |
| Immense 960x540 | liquides | 3,547 | 3,363 | 3,726 | 3,757 | 40 % |

Le coût est proportionnel à la surface en mouvement : environ x4,2 de Petite à Immense pour le sable (surface x9) et x8 pour les liquides. Le pire cas mesuré, 3,7 ms sur Immense, reste sous le budget natif de 4 ms mais sans marge, et dépasse le budget web (x2 plus lent que le natif, soit environ 7 ms contre 4 ms visés).

### Combat

Partie de 4 joueurs de 4 unités, carte Immense armée de poudre noire (28800 cellules sous le sol, rayures de 2 rangées sur 3), 4 dynamites tirées à tour de rôle. La poudre tombe à 93 cellules : la chaîne d'explosions a bien eu lieu. Durées de Game::step en ms.

| Taille | Ticks joués | Médiane | Moyenne | Pire tick | Dynamites |
|---|---|---|---|---|---|
| Petite | 1642 | 0,038 | 0,043 | 0,158 | 4 |
| Moyenne | 1872 | 0,027 | 0,035 | 0,166 | 4 |
| Grande | 1913 | 0,024 | 0,035 | 0,217 | 4 |
| Immense | 2365 | 0,027 | 0,063 | 0,343 | 4 |

Les explosions en chaîne ne sont pas le pire cas du step : 0,34 ms au pire sur Immense, très en deçà des scènes de sable et de liquides.

Coûts de l'état complet, médiane en ms (World pour le monde seul, Game pour l'état de partie en fin de scénario ci-dessus) :

| Taille | World::checksum | World::snapshot | Taille du snapshot | Game::checksum | Game::save | Taille du save |
|---|---|---|---|---|---|---|
| Petite | 0,057 | 0,098 | 60 273 octets | 0,057 | 0,121 | 97 594 octets |
| Moyenne | 0,128 | 0,219 | 136 654 octets | 0,129 | 0,264 | 218 810 octets |
| Grande | 0,224 | 0,406 | 240 684 octets | 0,225 | 0,474 | 393 225 octets |
| Immense | 0,507 | 0,961 | 540 169 octets | 0,509 | 1,111 | 888 281 octets |

Le checksum de l'hôte est calculé tous les CHECKSUM_INTERVAL = 60 ticks : 0,5 ms toutes les secondes sur Immense, négligeable.

### Réseau (Immense)

| Message | Taille brute | Taille encodée (postcard, après lz4) |
|---|---|---|
| MatchStart, carte assemblée vide | 34 octets | 39 octets |
| MatchStart, terrain plein (idle_terrain, pire cas courant) | 540 169 octets | 236 989 octets |
| Frame sans entrée | | 6 octets |
| Frame avec bouton et commande | | 8 octets |
| Resync, partie neuve avec poudre | 1 080 271 octets | 473 202 octets |
| Resync, partie neuve après 600 ticks | 1 082 498 octets | 474 993 octets |

Un resync de 475 Ko passe par la fragmentation du transport (MAX_PACKET) ; à 60 frames par seconde les Frames pèsent environ 0,4 Ko/s par joueur.

### Web

| Mesure | Valeur |
|---|---|
| sandfight.wasm (cargo xtask web --release) | 1 013 820 octets (587 415 le 2026-12-14, 722 950 plus tôt le 2026-12-15) |
| Temps de build, cible web nettoyée | 10,6 s |
| Temps de build, avec cache partiel | 17,0 s |

Le wasm a grossi de 40 % depuis la dernière mesure (ajout du réseau).

### Les trois postes les plus coûteux

| Rang | Poste | Chiffre | Cause probable |
|---|---|---|---|
| 1 | World::step, liquides sur Immense | 3,55 ms (40 % de chunks éveillés) | Chaque liquide actif relit les cellules voisines à chaque tick : `flow` appelle `empty_run` dans les deux sens (crates/sf-sim/src/step/mod.rs:192 et :210), `fall` teste trois cases (:162, :174), et la lave refait `can_fall`/`can_flow` (crates/sf-sim/src/step/liquid.rs:16-24, :29-32) plus `react_lava`. Chaque déplacement appelle `move_cell` (crates/sf-sim/src/step/mod.rs:227) qui remarque deux cellules pour le rendu et réveille un rectangle 3x3 via `ChunkGrid::mark` (crates/sf-sim/src/chunk.rs:50), ce qui maintient les chunks éveillés. |
| 2 | World::step, sable sur Immense | 2,07 ms (39 % de chunks éveillés) | Même mécanique : réveil par `mark` à chaque déplacement (crates/sf-sim/src/step/mod.rs:239, crates/sf-sim/src/chunk.rs:50-62) et relecture de `chunks.dirty` à chaque cellule dans la boucle de balayage (crates/sf-sim/src/step/mod.rs:117-139) ; le balayage visite aussi toutes les cellules des rectangles sales, vides comprises (:141). |
| 3 | Resync et snapshot sur Immense | 475 Ko de resync, 0,96 ms de World::snapshot, 1,11 ms de Game::save, 0,51 ms de checksum | `Game::save` sérialise toute la grille via postcard sans compression par plages (crates/sf-game/src/save.rs:124-129), d'où 1,08 Mo avant lz4 ; le snapshot de monde pousse des plages cellule par cellule (crates/sf-sim/src/encode.rs:102-123, :153-155, :210-228) ; le checksum traite quatre octets par cellule (crates/sf-sim/src/world.rs:127-136). |

## Optimisation de World::step 2026-12-15

Branche perf/sim-step, même machine et même exemple (`cargo run --release -p sf-sim --example perf_audit`). Le test `crates/sf-sim/tests/golden_step.rs` fige le checksum après 600 ticks des trois scènes sur Grande ; il est resté vert, le résultat est donc identique bit à bit.

Gardé : `ChunkGrid::mark` sans intersection ni union générique (bornes bornées à la main, chunk calculé par division non signée, cas d'un seul chunk traité directement, écriture des bornes seulement si elles changent), lecture de l'index du chunk une seule fois par rangée dans le balayage, `react_lava` qui ignore les voisins vides ou de lave.

Essayé et abandonné, sans gain mesurable ou plus lent : hachage de la cellule calculé une seule fois pour les liquides, accès direct aux cellules dans `drift` et `empty_run`, tête du hachage précalculée par colonne, `mark_render` sans branche.

Médiane en ms par tick (120 ticks depuis l'état initial) :

| Taille | Scène | Avant | Après |
|---|---|---|---|
| Petite | sable | 0,398 | 0,167 |
| Petite | liquides | 0,436 | 0,351 |
| Moyenne | sable | 0,509 | 0,360 |
| Moyenne | liquides | 0,935 | 0,763 |
| Grande | sable | 0,911 | 0,641 |
| Grande | liquides | 1,634 | 1,335 |
| Immense | sable | 2,065 | 1,447 |
| Immense | liquides | 3,547 | 2,823 |

Objectifs sur Immense : sable < 1,2 ms (atteint 1,45 ms) et liquides < 2,0 ms (atteint 2,82 ms). Ils ne sont pas atteints : le sable déplace environ 155 000 cellules par tick (9 ns par déplacement) et les liquides environ 110 000 pour 186 000 visites ; descendre plus bas demanderait de changer l'ordre de parcours ou les tirages, donc le comportement.
