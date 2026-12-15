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
