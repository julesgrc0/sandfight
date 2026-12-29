# Performances

## Rapport

### Méthode

Machine : Apple M4, release, exécution native pour la simulation et le réseau ; Chromium headless (SwiftShader, 1280x720) pour le web. Graine 1 pour les scénarios de stress, graine 7 pour la partie web `?stress`.

Commandes :

- `cargo run --release -p sf-stress` : scénarios de stress de la simulation, tailles Moyenne et Immense (options `--size`, `--scenario`, `--ticks`, `--repeat`).
- `cargo xtask perf check` : instructions de la préparation et de 240 ticks de chaque scénario, comparées à `docs/perf-budgets.json` (section "Instructions de la simulation").
- `cargo xtask net-stress --real --repeat 4` : délais, blocages et débit d'une partie à 4 sous huit conditions réseau, sur le modèle en mémoire et sur la vraie pile WebRTC.
- `cargo xtask site --release`, puis dans `web/` : `E2E_URL=<adresse du site construit> bun run test:draws` compte les appels WebGL de chaque image, et `bun run compare:images <site A> <site B>` compare deux dossiers `web/build` pixel par pixel. Vérifier que la taille de `/game/sandfight.wasm` servie est celle du dossier : le `bun run preview` de SvelteKit a déjà servi un ancien wasm.
- Natif, à lancer par l'utilisateur (ouvre une fenêtre) : `cargo run --release -p sf-app -- --bench-graphics 20`. Il écrit `bench-graphics.json`, qui contient maintenant les appels de dessin par catégorie (monde, décor, unités, effets, particules, HUD, texte), les changements de texture et les flushs estimés, en moyenne et au maximum par variation. Les mêmes compteurs s'affichent dans l'overlay F3.

### Scénarios de stress de la simulation

4 joueurs, 4 unités par joueur, 3 répétitions, ticks de simulation seuls (sans rendu). Colonnes : ms par tick (moyenne, p95, p99, max), chunks actifs et cellules visitées au maximum, cellules bougées au maximum, snapshot en octets et en ms, somme de contrôle en ms.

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

Les colonnes chunks actifs, cellules visitées et pixels sales atteignent la carte entière (Moyenne 60 chunks, 207 360 cellules ; Immense 220 chunks, 829 440 cellules) : le maximum est dominé par le premier tick, où tout le monde est sale. Il ne dit rien du régime établi ; les rectangles sales maximaux vont de 20 à 43 (Moyenne) et de 22 à 114 (Immense). Les pires ticks du déluge et de "tout" tombent au tick 120 (effondrement du barrage) et 190 (Immense, "tout").

Constats : hors eau, la simulation coûte moins de 0,2 ms en moyenne même sur Immense. Le déluge est le seul scénario qui approche le budget : 4,4 ms de p99 sur Immense, 8,0 ms avec tout le reste. La somme de contrôle (0,85 ms Immense) et le snapshot (2,5 ms Immense, 2,2 à 3,3 Mo) pèsent plus qu'un tick ordinaire : ils ne doivent jamais être calculés à chaque tick.

### Cellules au repos sautées

Machine virtuelle Linux 4 coeurs (non comparable au tableau Apple M4 ci-dessus), rien d'autre lancé, ancien (a2f633a) et nouveau binaire alternés 3 fois, meilleur des 3 passages, ms par tick (`sf-stress --size <carte> --scenario <scénario> --repeat 1`). Les deux versions donnent la même somme de contrôle sur les douze lignes. Les lignes Apple M4 ci-dessus datent d'avant ce changement et restent à refaire.

| Scénario | Carte | Moy. avant | Moy. après | Gain | p99 avant / après | Max avant / après |
| --- | --- | --- | --- | --- | --- | --- |
| explosions | Moyenne | 0,239 | 0,138 | -42 % | 0,45 / 0,30 | 1,72 / 0,67 |
| déluge | Moyenne | 0,483 | 0,335 | -31 % | 2,47 / 2,40 | 3,63 / 2,66 |
| réactions | Moyenne | 0,099 | 0,063 | -36 % | 0,28 / 0,17 | 1,72 / 0,66 |
| avions | Moyenne | 0,086 | 0,054 | -37 % | 0,28 / 0,20 | 1,77 / 0,72 |
| partie de bots | Moyenne | 0,059 | 0,037 | -37 % | 0,24 / 0,15 | 29,98 / 29,41 |
| tout | Moyenne | 1,402 | 0,625 | -55 % | 3,48 / 1,59 | 4,64 / 2,88 |
| explosions | Immense | 0,266 | 0,108 | -59 % | 0,75 / 0,49 | 9,76 / 2,15 |
| déluge | Immense | 2,464 | 1,375 | -44 % | 14,06 / 5,06 | 22,58 / 8,00 |
| réactions | Immense | 0,138 | 0,097 | -30 % | 0,31 / 0,25 | 5,95 / 2,29 |
| avions | Immense | 0,099 | 0,063 | -36 % | 0,47 / 0,35 | 6,18 / 2,29 |
| partie de bots | Immense | 0,066 | 0,037 | -44 % | 0,18 / 0,11 | 18,47 / 17,32 |
| tout | Immense | 4,083 | 2,286 | -44 % | 13,18 / 5,18 | 14,34 / 9,69 |

| Banc criterion | Avant | Après |
| --- | --- | --- |
| `step_idle_640x360` | 3,77 us | 0,46 us |
| `cluster_analysis_r16` | 44 us | 17 us |
| `explode_r16` | 84 us | 41 us |

- Une cellule qui ne peut ni bouger, ni réagir, ni vieillir est sautée, et une rangée de blocs sans rectangle sale l'est d'un coup. Les règles de déplacement lisent des masques de matières calculés à la compilation au lieu de comparer les matières une à une.
- Une explosion coûte deux fois moins : les feuilles du quadtree se lisent par rangées de 64 bits, plus cellule par cellule.
- La somme de contrôle et le snapshot ne changent pas : le format de la partie est le même.
- La mer simulée jusqu'aux bords avait ajouté 16 % au tick moyen de "tout" sur Immense (6,3 puis 7,2 ms, même type de machine) ; ce gain le reprend largement.

### Pic de placement, somme de contrôle et terrain calme

Même machine virtuelle, rien d'autre lancé, ancien et nouveau binaire alternés, meilleur temps de 2 passes (Immense) ou 3 (Moyenne). Les deux versions donnent la même somme de contrôle à la fin de chaque scénario. Les lignes Apple M4 ci-dessus datent d'avant ces changements et restent à refaire.

| Mesure | Avant | Après |
| --- | --- | --- |
| pire tick de "tout", Moyenne | 117,9 ms | 2,6 ms |
| pire tick de "tout", Immense | 247,6 ms | 8,0 ms |
| p99 de "tout", Immense | 6,61 ms | 6,49 ms |
| somme de contrôle, partie de bots, Moyenne | 0,65 ms | 0,19 ms |
| somme de contrôle, partie de bots, Immense | 2,56 ms | 1,19 ms |
| `checksum_640x360` (criterion) | 455 us | 121 us |
| partie de bots calme, Moyenne, 600 ticks : rectangles sales par tick | 6,7 | 0,002 |
| même partie : pixels redessinés par tick | 3 784 | 518 |

- Le pire tick venait du largage des unités : chaque position candidate recalculait le relief de toute la carte. Il est maintenant calculé une fois par largage.
- La somme de contrôle lit 8 octets à la fois ; les valeurs ne changent pas.
- Une unité immobile ne marque plus son rectangle comme sale à chaque tick. Il ne reste que le premier tick, où toute la carte est envoyée.

### Passage d'un futur à l'autre (pilule temporelle)

Carte Immense générée (graine 1), 4 joueurs, 4 unités par joueur, release, machine virtuelle Linux 4 coeurs partagée et très chargée pendant la mesure (charge moyenne autour de 20 ; non comparable au tableau Apple M4).

Banc : `cargo bench -p sf-game --bench time_split` mesure un tick qui change le futur affiché (`show_future`) : 24,9 ms (intervalle 23,5 à 26,4 ms).

Essai : `freeze` sans clone de la partie (séparation, snapshot de carte et événements retirés le temps de la sauvegarde puis remis). Ancien et nouveau binaire de mesure alternés 5 fois, médiane de 41 appels par passe, état et `save()` identiques octet pour octet. ms, minimum / médiane des 5 passes.

| Mesure | Avant | Après | Gain (minimum / médiane) |
| --- | --- | --- | --- |
| `freeze` | 12,9 / 13,1 | 12,2 / 12,7 | 6 % / 3 % |
| `thaw` (inchangé) | 5,7 / 7,6 | 5,5 / 5,7 | bruit |
| `show_future` | 18,8 / 20,3 | 19,1 / 19,5 | -2 % / 4 % |

Le gain reste sous 20 % : le code actuel est gardé. Le clone évité ne coûte que 0,4 ms. `thaw` ne refait déjà pas `MapScene::scan` (il passe par la lecture sans scan et reprend la scène courante).

Le temps part ailleurs (médiane de 3 passes, mesurées séparément) : sauvegarde 3,7 ms, compression LZ4 2,0 ms et somme de contrôle 2,1 ms dans `freeze` ; décompression 0,7 ms, puis lecture et validation de la sauvegarde (le reste des 9,5 ms) dans `thaw`. Les temps varient fortement d'une passe à l'autre (`load_frozen` de 6,0 à 9,7 ms).

### Réseau avec latence

Un hôte et trois clients, une commande datée toutes les 10 images, quatre passages de 50 s par ligne (douze pour `moyen` et `un-lent`), sur une machine virtuelle Linux à 4 coeurs. Les conditions de chaque profil et les deux réseaux sont décrits dans `docs/ARCHITECTURE.md`, "Réseau d'essai". "Délai" : temps entre l'envoi d'une commande et son application chez le joueur actif qui l'a donnée. "> 6 s" : commandes encore sans effet après 6 s. "Bloqué" : part du temps où un client attend au moins 50 ms. "Plus long" : plus longue attente d'affilée. "Retard max" : ticks de retard d'un client sur l'hôte. "Reprise" : temps pour rattraper l'hôte après une coupure. "Vu par les autres" (médiane / p95 / max) : temps entre une commande et son application chez les autres joueurs. "Hôte bloqué" : même mesure que "Bloqué", chez l'hôte. "Reprises en main" : fois où l'hôte a remplacé celui qui écrivait. "À-coups/min" : images où un client n'a rien de nouveau à jouer, par minute. Paquets et octets : tout ce que l'hôte échange.

| Profil | Pile | Délai moy / p95 / max | > 6 s | Bloqué | Plus long | Retard max | Reprise | Vu par les autres | Hôte bloqué | Reprises en main | À-coups/min | Paquets/s | Octets/s | État |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| local | modèle | 0 / 0 / 0 ms | 0 | 0,0 % | 17 ms | 15 | - | 67 / 100 / 117 ms | 0,0 % | 0 | 4 | 125 | 12654 | ok |
| local | réelle | 0 / 0 / 0 ms | 0 | 0,1 % | 52 ms | 16 | - | 83 / 116 / 134 ms | 0,0 % | 0 | 6 | 133 | 13657 | ok |
| bon | modèle | 0 / 0 / 0 ms | 0 | 0,2 % | 117 ms | 19 | - | 183 / 200 / 250 ms | 0,0 % | 0 | 15 | 125 | 12804 | ok |
| bon | réelle | 0 / 0 / 0 ms | 0 | 0,3 % | 116 ms | 19 | - | 183 / 200 / 250 ms | 0,0 % | 0 | 17 | 133 | 13777 | ok |
| moyen | modèle | 0 / 0 / 0 ms | 0 | 0,7 % | 167 ms | 22 | - | 184 / 250 / 300 ms | 0,3 % | 0 | 31 | 129 | 13219 | ok |
| moyen | réelle | 0 / 0 / 0 ms | 0 | 0,6 % | 117 ms | 22 | - | 184 / 250 / 284 ms | 0,3 % | 0 | 30 | 141 | 14582 | ok |
| mauvais | modèle | 0 / 0 / 0 ms | 0 | 1,9 % | 550 ms | 41 | - | 433 / 484 / 567 ms | 1,0 % | 0 | 91 | 142 | 14741 | ok |
| mauvais | réelle | 0 / 0 / 0 ms | 0 | 2,0 % | 567 ms | 42 | - | 433 / 500 / 550 ms | 0,9 % | 0 | 93 | 206 | 21022 | ok |
| un-lent | modèle | 0 / 0 / 0 ms | 0 | 0,8 % | 334 ms | 32 | - | 266 / 350 / 384 ms | 0,3 % | 0 | 44 | 130 | 13355 | ok |
| un-lent | réelle | 0 / 0 / 0 ms | 0 | 1,0 % | 333 ms | 29 | - | 266 / 383 / 433 ms | 0,5 % | 0 | 47 | 153 | 15797 | ok |
| rafales | modèle | 0 / 0 / 0 ms | 0 | 2,8 % | 1350 ms | 85 | - | 183 / 584 / 1067 ms | 1,4 % | 0 | 109 | 124 | 12731 | ok |
| rafales | réelle | 0 / 0 / 0 ms | 0 | 2,3 % | 983 ms | 67 | - | 183 / 467 / 633 ms | 0,8 % | 0 | 88 | 134 | 13884 | ok |
| coupure | modèle | 0 / 0 / 0 ms | 0 | 2,2 % | 3067 ms | 193 | 1750 ms | 183 / 250 / 3234 ms | 0,0 % | 0 | 86 | 123 | 12671 | ok |
| coupure | réelle | 0 / 0 / 0 ms | 0 | 3,0 % | 3084 ms | 193 | 1767 ms | 183 / 234 / 3233 ms | 0,8 % | 1 | 112 | 130 | 13561 | ok |
| arrivee | modèle | 0 / 0 / 0 ms | 0 | 4,9 % | 7000 ms | 422 | 3950 ms | 183 / 200 / 1050 ms | 0,0 % | 0 | 181 | 121 | 12397 | ok |
| arrivee | réelle | 0 / 0 / 0 ms | 0 | 4,4 % | 6206 ms | 374 | 3467 ms | 183 / 200 / 383 ms | 0,0 % | 0 | 163 | 129 | 13432 | ok |

Version précédente (protocole 11), même modèle :

| Profil | Délai moy / p95 / max | > 6 s | Bloqué | Plus long | Paquets/s | Octets/s |
| --- | --- | --- | --- | --- | --- | --- |
| bon | 133 / 134 / 134 ms | 0 | 0,1 % | 50 ms | 345 | 33474 |
| moyen | 257 / 400 / 5583 ms | 0 | 20,3 % | 1133 ms | 370 | 36074 |
| mauvais | 1444 / 4250 / 5983 ms | 17 | 72,5 % | 3350 ms | 428 | 43111 |
| un-lent | 625 / 1966 / 5900 ms | 0 | 24,7 % | 3350 ms | 371 | 36534 |

Constats :

- Le joueur actif n'attend plus personne : sa commande agit dans l'image où il la donne, sur les huit profils et les deux réseaux. Avant, elle attendait l'accord de l'hôte : 133 ms sur `bon`, 1,4 s en moyenne sur `mauvais`.
- Un paquet perdu ne retient plus les suivants : la partie passe par un canal sans retransmission, et chaque message répète ce qui n'est pas encore confirmé. Bloqué 1,9 à 2,0 % au lieu de 72,5 % sur `mauvais`, 0,6 à 0,7 % au lieu de 20,3 % sur `moyen`.
- L'hôte échange 121 à 206 paquets par seconde au lieu de 345 à 428, et 12 397 à 21 022 octets au lieu de 33 474 à 43 111.
- Les autres joueurs voient une commande 183 ms (médiane) après son auteur sur `bon`, 433 ms sur `mauvais`. Ils n'agissent pas pendant ce tour.
- Après une coupure, un joueur rejoue dès que la connexion revient : 3067 à 3084 ms d'attente pour 3 s de coupure, puis 1,8 s pour rattraper l'hôte. Sur la vraie pile native, trois essais par durée, plus longue attente : 4,1 s pour 4 s de coupure et 9,1 s pour 9 s, au lieu de 7 s et d'une partie perdue avec le protocole 11.
- S'il faut lui renvoyer l'état, c'est une différence avec la carte de la manche : 125 à 1 555 octets sur Immense au lieu de 473 à 475 Ko.
- `arrivee` compte comme bloqué le temps avant que le retardataire ait la partie (4,4 à 4,9 %).
- Entre le modèle et la vraie pile, la part bloquée diffère de 0,8 point au plus.

### Draw calls web mesurés

`bun run test:draws` dans `web/` joue six scènes dans Chromium sans écran et compte les appels WebGL de chaque image. L'horloge de la page est simulée : les deux versions jouent exactement les mêmes images. "Avant" est main à a2f633a. Moyenne / maximum par image.

| Scène | Draw calls avant | Draw calls après | Changements de texture avant | Changements de texture après |
| --- | --- | --- | --- | --- |
| menus | 56,1 / 84 | 3,0 / 3 | 57,1 / 85 | 4,0 / 4 |
| réglages | 103,3 / 114 | 3,0 / 3 | 104,3 / 115 | 4,0 / 4 |
| partie de 4 bots | 195,8 / 213 | 5,0 / 5 | 199,0 / 968 | 7,2 / 134 |
| tour d'un joueur, visée et inventaire | 69,4 / 75 | 5,1 / 8 | 73,4 / 83 | 8,0 / 22 |
| séparation temporelle | 75,8 / 82 | 7,6 / 9 | 80,1 / 90 | 11,9 / 23 |
| partie sur téléphone | 109,4 / 122 | 5,0 / 5 | 112,4 / 125 | 7,0 / 7 |

- Sprites, icônes, lettres et rectangles viennent de la même page de textures de 2048x512 : ils partent dans un seul lot au lieu d'un lot par changement d'image. Il reste la texture du monde, les cibles de rendu et les lumières.
- Les pointes de changements de texture viennent de la première image d'une partie, qui envoie le terrain et les images : 134, contre 968 avant. Raylib lie la texture à chaque rectangle envoyé.
- Le rendu n'a pas changé : 50 captures sur 50 identiques au pixel entre les deux versions (`bun run compare:images`, menus, saisons, réglages, parties, zooms, téléphone).
- La CI échoue au-delà de 5 draw calls par image dans les menus, et de 10 en moyenne ou 15 au plus en partie.

Travail du processeur par image, partie de 4 bots sur Immense pendant 12 s, graine 7, médiane de 3 enregistrements alternés (`cargo xtask profile record`), machine virtuelle Linux 4 coeurs, rien d'autre lancé. Avant / après, en ms ; simulation et dessin compris.

| Cible | Moyenne | p95 | p99 | Max | Gain moyen |
| --- | --- | --- | --- | --- | --- |
| natif | 0,93 / 0,57 | 1,16 / 0,71 | 1,28 / 0,82 | 15,5 / 11,9 | -39 % |
| web | 0,81 / 0,58 | 0,78 / 0,66 | 1,17 / 0,92 | 136,2 / 44,7 | -28 % |

- En natif, la préparation des lots passe de 0,40 à 0,14 ms par image et un tick de simulation de 0,080 à 0,052 ms.
- Le maximum est la première image de la partie : terrain simulé, peint et envoyé en entier. Sur le web, le chargement des sons (85 à 93 ms) y tombe dans deux passages sur trois avant et un sur trois après, d'où l'écart entre 136 et 45 ms. Sans lui, elle prend 51 puis 45 ms.
- Le processus graphique de Chromium, en rendu logiciel, travaille 8 % de moins par image (19,8 puis 18,1 ms, 600 images, 4 passages alternés). Une vraie carte graphique n'a pas été mesurée.

### Mesures complémentaires (lot d'intégration)

- Clusters (`crates/sf-sim/src/cluster.rs`) : analyse seule (quadtree et étiquetage, zone de rayon 16 + 24 en terre pleine) environ 0,11 ms ; `explode_r16` 324 us avec clusters contre 337 us avant (bruit de mesuré, budget de +0,3 ms tenu) ; `step_busy_480x270` environ 56 us contre 62 us (aucune régression). Sur Immense (1280x648) l'analyse de génération prend 1,5 à 5,0 ms, soit 3 à 6 pour cent d'une génération de 56 à 159 ms (une seule passe, forte variance).
- Météo (`crates/sf-app/src/weather.rs`, `cargo run --release -p sf-app --example weather_cost`, 10 000 itérations, 160 particules) : mise à jour 0,68 à 0,70 us par appel, parcours des points 0,03 us. Dessin : 160 rectangles (420 pour les coeurs) dans le lot par défaut, soit un draw call de plus par image par déduction de rlgl, non mesuré en natif.
- Génération avec bâtiments (Petite, 2 joueurs) : 4,25 à 4,9 ms selon la série, aucune régression constante visible malgré le bruit de mesuré.
- DrawStats classe les appels de dessin du décor, des bâtiments, de la météo et du fond d'accueil en catégories Décor, Monde et Particules.

### Profileur

| Mesure | Natif | Web | Cible |
| --- | --- | --- | --- |
| Une portée | 59 ns | 206 ns | 100 ns, 400 ns |
| Un compteur | 31 ns | 102 ns | - |
| Événements par image d'une partie Immense | 94 à 99 | 97 à 109 | - |
| Surcoût par image | 5 us | 18 à 21 us | 100 us |
| Part du temps d'image qui porte un nom | 99 à 100 % | 96 à 97 % | 95 % |
| Ouverture de la page d'une partie de 60 s | 0,3 s | - | 2 s |

Mesuré sur une machine virtuelle Linux avec `cargo run --release -p sf-profile --features profile --example cost` (compilé pour emscripten et lancé avec node pour la colonne Web) et des enregistrements de `cargo xtask profile record`. La version publiée ne contient aucun point de mesure.

### Du geste à l'image

`image.reaction` va de l'instant d'un appui (`event.timeStamp` de `keydown`, `mousedown`, `touchstart`) à la fin du dessin de la première image qui a joué un tick ensuite. `image.recul` est le retard que l'interpolation ajoute à l'écran : `(1 - alpha) x 16,7 ms`, nul sans interpolation. Les deux n'existent que dans les constructions de développement ou `--features profile` ; en natif, seul le recul est mesuré.

Calage : un rythme exact (1/30, 1/60, 1/120 ou 1/240 s) est pris quand la durée moyenne des images en est à moins de 0,4 ms, et gardé tant qu'elle reste à moins de 1,2 ms : une image perdue ne le fait pas lâcher. Tant qu'il est pris, le temps avance par pas entiers de ce rythme, l'accumulateur est aligné sur un multiple du rythme (au plus un tick) et `alpha` vise le tick à venir, quelle que soit la phase à laquelle le rythme a été trouvé ; le reste est rendu plus tard par un pas de plus. Hors de ces rythmes, rien ne change.

`cargo xtask profile record --web --size Moyenne --seconds 20 --preset <p>`, partie de bots, 3 passages alternés par version. Base : main 819ee67 fusionné dans la branche ; "avant" est le même arbre avec le pas de temps d'avant le calage. Moyennes en ms, `réaction + recul` passage par passage.

| écran du banc | préréglage | avant | après |
|---|---|---|---|
| 640x360, 60 images/s | Qualité | 13,1 ; 11,7 ; 21,7 (moyenne 15,5) | 10,8 ; 11,9 ; 10,4 (moyenne 11,0, soit -29 %) |
| 640x360, 60 images/s | Équilibré | 9,6 ; 10,2 ; 9,6 | 10,2 ; 10,0 ; 9,9 |
| 1280x720, 51 à 58 images/s | Qualité | 19,5 ; 19,5 ; 19,2 (moyenne 19,4) | 19,9 ; 18,5 ; 16,9 (moyenne 18,4, soit -5 %) |
| 1280x720, 51 à 58 images/s | Équilibré | 11,4 ; 11,3 ; 11,5 | 10,0 ; 10,2 ; 11,9 |

En 1280x720, le rendu logiciel du banc ne tient pas 60 images/s : le rythme n'est reconnu que par moments et le gain varie d'une série à l'autre (-22 % sur une série précédente, -5 % sur celle-ci). En Qualité avant calage, le recul dépend de la phase de l'accumulateur au début de la partie, entre 0 et 16,7 ms (1,2 à 11,5 ms en 640x360 sur ces passages) ; après, il reste entre 0,7 et 2,1 ms en 640x360. En Équilibré, sans interpolation, l'écart reste dans la dispersion du banc.

La mesure s'arrête à la fin du dessin : elle ne voit ni la composition du navigateur, ni l'affichage, ni la dalle. Pour le mesurer sur un Mac ou un téléphone :

1. choisir le préréglage, afficher F3 et noter les deux ;
2. filmer à 240 images/s, l'écran et le doigt dans le cadre ;
3. compter les images entre le contact et le premier changement à l'écran (1 image = 4,17 ms) ;
4. refaire 10 essais et garder la médiane, avec le préréglage noté.

### Chargement de `/play`

De l'ouverture de `/play` au menu (disparition de la barre de progression), Chromium neuf, cache vide, réseau limité par CDP à 1,6 Mbit/s et 150 ms, processeur ralenti 4 fois, réponses en gzip comme sur GitHub Pages, service worker bloqué. 3 passages alternés par version.

| Version | passages | médiane | octets reçus |
|---|---|---|---|
| main 819ee67 | 7 464 ; 7 145 ; 7 264 ms | 7 264 ms | 1 068 889 |
| branche | 6 404 ; 6 723 ; 6 608 ms | 6 608 ms | 903 474 |

### Branche contre main en wasm

Profil web de chaque version, sous Node, main 819ee67 contre la branche. Sommes de contrôle identiques entre main et la branche, en natif comme en wasm, sur les 12 scénarios de `sf-stress`.

- Ticks, 4 passages alternés, meilleur passage : -16 à +2 % selon le scénario, moyenne géométrique -2,3 %.
- Génération de la carte Immense, 16 passages alternés, meilleur passage : 465 et 463 ms (2 joueurs), 450 et 448 ms (4 joueurs). Les médianes varient de -6 à +4 %.
- `Game::new` sur une carte Immense : 16 ms sur main, 17 à 18 ms sur la branche au meilleur passage (+10 %).

### Boucles de développement

Machine virtuelle Linux à 4 coeurs de 2,3 GHz (non comparable au tableau Apple M4 ci-dessus), rien d'autre lancé, compilation comprise. "Avant" est main à ab26746. Avant et après sont mesurés en alternance, la même nuit, médiane de 3 passages (un seul pour l'espace neuf d'avant). La modification est une ligne en tête de `battle_frame` (`sf-app`), `visit` (`sf-sim`) ou `Game::step` (`sf-game`), des fonctions au coeur de leur crate.

Un résident vérifie chaque enregistrement (section "Tests et vérification continue" de [ARCHITECTURE](ARCHITECTURE.md)). Il y a donc deux temps : de l'enregistrement au verdict, quand la commande part en même temps que l'enregistrement, et de la commande au verdict, quand elle part une fois que le résident a fini.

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

| Situation | Facteur dès l'enregistrement | Facteur dès la commande | Ce qui borne le premier temps |
| --- | --- | --- | --- |
| `sf-app` modifiée, tous les tests touchés | 3,9 | 135 | rustc sur une ligne de `sf-app`, 2,2 s sur un seul coeur |
| `sf-sim` modifiée, tests rapides | 1,2 | 208 | 47 s de calcul, donc 11,9 s sur 4 coeurs |
| `sf-game` modifiée, tests rapides | 1,7 | 280 | 43 s de calcul, donc 10,7 s |
| `sf-game` modifiée, tous les tests | 1,6 | 700 | 102 s de calcul, donc 25,6 s |
| rien de modifié | 24 | 24 | `cargo run` et rustup, 0,067 s ; le programme seul répond en 0,004 s |
| suite complète, déjà compilée | 1,1 | - | 151 s de calcul, donc 37,8 s |
| CI locale, `sf-app` modifiée | 2,7 | 206 | rustc, puis clippy |
| espace de travail neuf, compilé et vérifié | 155 | - | |
| quatre agents à la fois, quatre espaces | 1,9 | 360 | le calcul des quatre sur 4 coeurs |
| version web, `sf-app` modifiée | 1,1 | - | rustc et l'édition de liens d'emscripten, 2,6 s ; `cargo xtask web --watch` reconstruit sans commande |

- Le second temps suppose que le résident a eu le premier pour travailler. Un agent qui modifie et teste dans la même commande attend le premier : d'où la consigne de lancer la commande à part.
- `cargo xtask web --watch` : 4,9 s entre le fichier enregistré et la page rechargée, sans commande à lancer (relevé de la vague 2).
- Un espace neuf copie par liens le `target` le plus proche : 0,3 s pour 3 Go, 9,5 s pour un `target` de 14 Go gonflé par une journée de travail. La première modification de `sf-app` y prend 9,7 s au lieu de 2,5, une fois par crate : le cache incrémental de rustc dépend du dossier.
- `sf-sim` et `sf-game` gagnent peu dès l'enregistrement parce que la modification mesurée touche vraiment presque tous leurs tests. Une fonction de `sf-app` en relance 7 à 134 sur 2480.
- La suite compte 2480 tests, contre 2147 à ab26746. Ce chantier n'a retiré aucun test du jeu ; les 18 tests de l'ancien lanceur sont partis avec lui, remplacés par 102 pour le nouveau et le résident.
- La sélection par test lit des fichiers objets ELF, donc sous Linux seulement. Sous macOS et Windows, la clé couvre le binaire de tests entier ; le résident y marche aussi.
- Rendu en build de développement (`--bench-graphics 1` sous Xvfb, rendu logiciel) : image moyenne 5 % plus courte en mode libre, envoi du terrain de 0,006 à 0,001 ms par image.

### Intégration continue

Relevé sur GitHub, dépôt public (Linux à 4 coeurs), caches chauds. "Avant" : ab26746, médiane de 3 passages. "Après" : la pull request de ce chantier, 2 passages.

| Contrôle | Avant | Après | Quand |
| --- | --- | --- | --- |
| `linux`, pull request | 257 s | 52 et 62 s | chaque poussée |
| `linux`, main | 257 s | environ 150 s, tous les tests relancés | chaque poussée |
| jeu web et page de jeu | 217 s | 142 et 174 s, ou 8 s quand rien d'utile au web n'a changé | chaque poussée |
| Windows | 469 s | 332 s | main, lundi, publication, étiquette |
| macOS | 457 s | 207 s | main, lundi, publication, étiquette |
| Android | 575 s | inchangé | main, publication, étiquette |
| iOS | 953 à 1213 s | inchangé | main, publication, étiquette |
| Temps de machine par poussée sur une pull request | 8 min | 1 à 4 min | |
| Attente du dernier contrôle d'une pull request | 4,3 min | 1 à 3 min | |
| Coût d'une poussée si le dépôt est privé | environ 0,08 $ (estimé) | environ 0,04 $ (estimé) | |

- Une pull request reprend le dossier de compilation et les verdicts du dernier passage de main : elle ne recompile et ne relance que ce qu'elle touche. main relance tout.
- Ce qui borne `linux` : 22 s pour démarrer la machine, récupérer le code et télécharger 740 Mo de cache.
- Ce qui borne le web : 80 s de scénarios dans un vrai navigateur, répartis sur trois processus. Le plus long en prend 38 à lui seul.
- Caches froids, après un changement de dépendances ou de profil : `linux` 310 s, web 165 à 270 s.
- Dépôt public : minutes gratuites. Dépôt privé : machines Linux à 2 coeurs, minute à 0,006 $ sous Linux, 0,010 $ sous Windows et 0,062 $ sous macOS. Les 12 $ mensuels du forfait Free couvrent alors une bonne centaine de poussées, passages du lundi compris, contre 21 avant.

### Instructions de la simulation

`cargo xtask perf check` compte sous cachegrind les instructions de `sf-stress` (release, compilation non incrémentale) : carte Moyenne, graine 1, un passage. `preparation` est la carte, le départ d'une partie de bots et son premier tick ; chaque scénario compte 240 ticks moins un passage d'un tick du même scénario. `GLIBC_TUNABLES` retire les variantes AVX-512, AVX2, ERMS, FSRM et BMI2 de la glibc, pour que le compte dépende peu du processeur. Linux et valgrind seulement. Ce sont des instructions, pas des temps : ni les défauts de cache ni le parallélisme ne se voient.

| Compte | Budget (instructions) |
| --- | --- |
| preparation | 702 243 633 |
| explosions | 541 931 996 |
| deluge | 2 743 808 979 |
| reactions | 57 731 518 |
| avions | 98 975 207 |
| partie | 41 628 342 |
| tout | 3 309 901 113 |

- La commande échoue au-delà de 2 % d'un budget et invite à le baisser en dessous de 2 % ; `--update` réécrit les budgets.
- Quatre passages, dont un pendant une compilation : écart d'au plus 0,03 % (`partie`, le plus petit compte ; la mise en texte des temps mesurés par `sf-stress` varie), moins de 0,01 % pour les autres.
- La même commande vérifie la taille gzip quand `target/web-dist` existe.
- Durée sur la machine virtuelle Linux 4 coeurs, d'autres travaux en cours : 28 s à chaud, 99 s avec un dossier de compilation vide (compilation de xtask comprise, `CARGO_BUILD_JOBS=2`). La CI la lance dans le job `linux` après `cargo xtask ci`.

### Bots : coût d'un appel

Mesure : `cargo test --release -p sf-game --test suite -- --ignored --nocapture every_bot_tick`, machine virtuelle Linux 4 coeurs, natif. Pour chaque ligne, 3 parties sur Immense (graines 1, 5 et 9), 4 joueurs de 4 unités, 12 tours, 18 000 à 21 000 appels de `Bot::input` ; temps d'un appel, meilleur de trois passages du même tick. Réflexion : ticks entre le début du tour et le plan, au pire. "Avant" : une destination entière par tick, le reste en un seul tick.

| Niveau, engins | p99 avant / après | p99,9 avant / après | max avant / après | Pire étape avant / après | Réflexion avant / après |
| --- | --- | --- | --- | --- | --- |
| Faible, sans | 1,2 / 1,5 ms | 3,2 / 2,4 ms | 6,5 / 3,0 ms | prévision / prévision | 6 / 10 |
| Faible, avec | 1,4 / 1,3 ms | 3,3 / 1,8 ms | 4,7 / 2,7 ms | prévision / copie de la partie | 6 / 10 |
| Moyen, sans | 1,7 / 1,3 ms | 3,7 / 1,9 ms | 4,7 / 2,6 ms | armes / prévision | 6 / 25 |
| Moyen, avec | 1,8 / 1,2 ms | 3,4 / 1,8 ms | 4,9 / 2,6 ms | engins / copie de la partie | 8 / 26 |
| Fort, sans | 2,3 / 1,4 ms | 4,0 / 2,1 ms | 12,5 / 3,3 ms | prévision / prévision | 16 / 62 |
| Fort, avec | 3,2 / 1,8 ms | 5,0 / 2,7 ms | 12,8 / 3,4 ms | prévision / prévision | 18 / 63 |

Objectif : aucun appel au-dessus de 5 ms, réflexion de 90 ticks au plus ; tenu. La réflexion pressée (moins de 2 s de tour, unité en feu) simule quatre fois plus par tick : en l'imposant à tous les tours, le pire appel va de 4,6 à 7,8 ms.

Ce qui coûtait : retour en arrière de la pilule temporelle rejoué dans la prévision (13 à 20 ms), recherche de fuite entière dans la prévision (3 à 5 ms), choix d'un engin (5 à 11 ms), armes d'une destination (3 à 7 ms). Sur le web (2 à 3 fois plus lent), non mesuré.

### Référence précédente

Derniers chiffres connus sur la machine de référence. Une nouvelle mesure remplace la ligne correspondante.

| Mesure | Valeur | Budget |
|---|---|---|
| step_sand_rain_640x360 | 1,03 ms | < 4 ms |
| step_water_pool_640x360 | 473 us | < 4 ms |
| step_idle_640x360 | 1,5 us | < 0,2 ms |
| step_busy_480x270 | 12 us | indicatif |
| explode_r16 | 9,7 us | indicatif |
| snapshot_640x360 | 389 us | indicatif |
| checksum_640x360 | 226 us | indicatif |
| bot_plan_turn | 2,15 ms | < 20 ms |
| World::step Petite 320x180, sable / liquides | 0,167 / 0,351 ms | indicatif |
| World::step Moyenne 480x270, sable / liquides | 0,360 / 0,763 ms | indicatif |
| World::step Grande 640x360, sable / liquides | 0,641 / 1,335 ms | indicatif |
| World::step Immense 960x540, sable / liquides | 1,447 / 2,823 ms | objectifs 1,2 / 2,0 ms non atteints |
| World::step Immense, repos | 0,003 ms | indicatif |
| Game::step, partie de 4x4 unités sur Immense, pire tick | 0,343 ms | indicatif |
| World::checksum / snapshot Immense | 0,507 / 0,961 ms | indicatif |
| mapgen::generate Immense 1280x648 (64 graines, 2 et 4 joueurs, release), mesuré dans le conteneur cloud, environ 3 fois plus lent que la machine de référence | 341 ms en moyenne (95 % des cartes sous 491 ms, maximum 869 ms, 877 ms avec Game::new) ; l'ancien générateur, sans caves en profondeur, y prenait 124 ms | < 1 200 ms au pire dans ce conteneur |
| mapgen::generate Moyenne 640x324 (64 graines, 2 et 4 joueurs, release), même conteneur | 73 ms en moyenne (95 % des cartes sous 147 ms, maximum 188 ms, 190 ms avec Game::new) | < 300 ms au pire dans ce conteneur |
| Game::new Moyenne / Immense | 0,30 / 1,2 ms | indicatif |
| Game::save Immense | 1,111 ms, 888 281 octets | indicatif |
| MatchStart Immense, terrain généré / avec carte | 5 / 677 octets | indicatif |
| Report d'un tick, sans entrée / avec bouton et commande | 14 / 16 octets | indicatif |
| Resync Immense, partie neuve / après 10 s de jeu | 125 / 1 555 octets (473 213 / 475 030 en entier) | indicatif |
| Connexion d'un hôte et de deux joueurs en local | 1,26 s | indicatif |
| sandfight.wasm | 2 032 264 octets | mesuré |
| sandfight.js et sandfight.wasm, gzip | 887 849 octets | 950 000 octets (`docs/perf-budgets.json`, +1 % toléré), en attendant l'optimisation |
| Build web, cible nettoyée / cache partiel | 10,6 / 17,0 s | mesuré |

### Réglages graphiques et banc natif

Seuls le rendu et la cadence varient ; la simulation reste à 60 ticks/s pour tous les préréglages.

| Option | Économie | Équilibré (défaut) | Qualité | Ultra |
| --- | --- | --- | --- | --- |
| Limite d'images (natif / web) | 30 / 30 | 60 / Écran | 120 / Écran | Illimitée / Écran |
| Interpolation | non | non | oui | oui |
| Animations | oui | oui | oui | oui |
| Secousses | non | oui | oui | oui |
| Particules (par explosion, plafond) | aucune | 12, 200 | 32, 600 | 80, 2000 |
| Éclairage des explosions | non | non | non | oui |
| Brouillard animé | non | oui | oui | oui |
| Terrain | 30 Hz | chaque image | chaque image | chaque image |

La synchro verticale (native, oui par défaut) et l'affichage des performances ne dépendent pas du préréglage.

Mesures : `sandfight --bench-graphics 20` (natif, release, Apple M4, fenêtre 1280x720 Retina, partie de 4 bots moyens sur Immense, graine 7, 1 s d'échauffement exclue puis 20 s de combat par ligne ; résultats aussi écrits dans bench-graphics.json). Mode libre : limite illimitée, sans synchro verticale (coût de rendu seul). Mode limite : limite du préréglage, sans synchro verticale. La colonne décor (`scenery_ms` dans le JSON) est le temps CPU moyen par image de `Scenery::advance` et de `SceneryView::draw`, mesuré comme l'envoi de texture ; la ligne de variante "-décor" rejoue la partie Équilibré sans `Scenery` ni paroi des grottes, pour isoler le coût du décor dans le temps d'image.

| Préréglage | Libre : image moy. (ms) | Libre : p99 / max (ms) | Limite : images/s | Limite : image moy. (ms) | Simulation (ms/tick) | Envoi texture (ms) | Particules max |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Économie | 0,72 | 2,58 / 5,61 | 29,2 | 34,2 | 0,03 | 0,02 | 0 |
| Équilibré | 0,65 | 1,71 / 5,17 | 57,0 | 17,5 | 0,03 | 0,02 | 60 |
| Qualité | 0,66 | 1,67 / 2,77 | 110,0 | 9,1 | 0,04 | 0,01 | 160 |
| Ultra (avec lumière) | 1,17 | 2,89 / 6,43 | 916 | 1,09 | 0,02 | 0,00 | 400 |

Coût de chaque option, à partir de Équilibré en mode libre (image moyenne) : base 0,62 ms ; interpolation 0,67 ms ; particules au maximum 0,65 ms (400 grains) ; sans particules 0,68 ms ; sans animations 0,66 ms ; terrain à 30 Hz 0,66 ms ; lumière des explosions 1,19 ms (+0,57 ms, presque le double). Seule la lumière coûte réellement : elle est donc réservée à Ultra. L'option Animations et le brouillard animé n'ont pas été isolés (le brouillard n'existe que pendant la construction, absente d'une partie de bots) ; Économie et Équilibré sont indiscernables en libre (0,68 et 0,66 ms), le gain d'Économie vient de la limite à 30 images/s (charge par seconde moitié moindre) et du terrain à 30 Hz.

Avec synchro verticale (écran 60 Hz de cette machine) : Économie 29,2 images/s, Équilibré 58,1, Qualité et Ultra 60,0, image maximale 20 à 23 ms. Simulation : 0,02 à 0,04 ms par tick, soit moins de 0,3 % du budget de 16,7 ms, quel que soit le préréglage.

Mesures du 2026-12-15, après le ressort de suivi de la caméra et Animations activé en Économie.

Vérifications automatiques du même banc : la somme de contrôle du monde au tick 600 est identique pour toutes les parties du banc (préréglages, modes et variantes), et un test d'intégration (crates/sf-app/src/suite/determinism.rs) montre le même monde pour des pas d'image de 1/30 à 1/240 s. Les fondus et animations durent la même chose à 30 et 144 images/s à 1 % près (zoom de caméra 0,118 s contre 0,115 s, traînée de barre 1,661 s contre 1,669 s). Caméra : avec le ressort amorti et la vitesse plafonnée, le pas maximal par image tombe à 0,8 à 1,8 px en mode libre, 4,4 px à 111 images/s, 8,5 px à 57 images/s et 16,5 px à 29 images/s (contre 41 à 82 px avant). Le compteur de sauts (pas supérieur à 4 px et à 3 fois la vitesse médiane) monte à 97 à 286 en mode limite : la caméra est immobile la plupart du temps, la vitesse médiane est quasi nulle et le plancher de 4 px est franchi par tout déplacement normal à basse cadence ; seul le pas maximal reste significatif. Sans animations, la caméra se téléporte sur sa cible (184 px, comportement voulu).

Sections détaillées de la version précédente, en résumé : génération de carte et lancement d'une partie (Immense 41,5 ms en moyenne, 46,3 ms au pire, budget 60 ms ; Moyenne 9,4 ms contre 20 ms), simulation au repos (0,006 à 0,017 ms par tick, aucun chunk éveillé), décor de l'île (Scenery::advance 0,0002 ms en moyenne ; paroi des grottes environ +0,46 ms par envoi entier), fond animé du menu (0,043 ms par tick en moyenne), bots en 1 contre 1 (morts de leur propre fait de 15 % à 1,6 %, bot_plan_turn Fort 4,92 ms), audit Lighthouse du site (scores de 100 hors performance mobile). Les détails complets sont dans l'historique git de ce fichier.

### Taille du bundle web

Machine virtuelle Linux à 4 coeurs. Taille : sandfight.js et sandfight.wasm en gzip. Ticks : moyenne géométrique des 12 scénarios de stress en wasm sous Node. Image : médiane d'une image de `partie` Moyenne dans Chromium. Sommes de contrôle identiques entre natif et wasm pour toutes les variantes.

Variantes comparées, mesures du commit 840c4f9 :

| Variante | gzip | Ticks | Carte Immense | Image |
| --- | --- | --- | --- | --- |
| départ (840c4f9) | 888 495 | référence | 152 ms | 0,57 à 0,66 ms |
| tout en taille, sf-game en "s", LTO fat, lien -Oz | 620 818 | +4 à +20 % selon le scénario | 229 ms | non mesurée |
| idem, simulation et dépendances en 3 | 659 218 | +5,7 % | 162 ms (sf-game en 3) | non mesurée |
| LTO thin, simulation en 3, interface en "z", lien -O3 | 704 916 | +0,3 % | non mesurée | 0,66 à 0,74 ms |
| retenue : idem, interface en "s" | 724 830 | +0,3 % | non mesurée | 0,66 à 0,78 ms (même série : départ 0,64 à 0,66 ms) |
| tout en 3, raylib réduit, Closure | 794 535 | non mesurés | non mesurée | 0,58 ms |

Variante retenue sur la base c16df83 (avec le tutoriel). La taille est celle de la version publiée ; l'image vient de `cargo xtask profile record --web --size moyenne --seconds 12` (construction avec mesures, préréglage Équilibré), 3 passages alternés.

| Mesure | Avant | Après |
| --- | --- | --- |
| gzip | 970 698 octets | 807 644 octets |
| sandfight.wasm | 2 205 523 octets | 1 813 835 octets |
| image, médiane | 0,91 à 0,93 ms | 0,93 à 0,95 ms |

Avec la mesure du geste, le calage, la lecture sur événement et les sons à la demande : 808 131 octets en gzip, 1 814 171 octets de wasm. La correction du calage ajoute 134 octets et la PR 19 1 241 octets : 809 506 octets en gzip, 1 816 922 octets de wasm.

Retraits essayés, chacun de moins de 5 Ko : emmalloc 2,7 Ko et réglages décodés par une seule voie serde 0,7 Ko, abandonnés ; options gestes, PNG et TTF 1,3 Ko, dont seuls PNG et TTF sont retirés.

## Objectifs d'amélioration

### Budgets par scénario

Budgets natifs sur la machine de référence ; les budgets web sont le double.

| Scénario | Budget par tick | Mesure actuelle | État |
| --- | --- | --- | --- |
| explosions, réactions, avions, partie de bots (Moyenne et Immense) | p99 < 0,5 ms | p99 0,10 à 0,19 ms | tenu |
| déluge Moyenne | p99 < 2 ms | 1,18 ms | tenu |
| déluge Immense | p99 < 3 ms, max < 6 ms | 4,45 ms, 5,66 ms avant les cellules au repos sautées (-64 % et -65 % sur machine virtuelle) | à remesurer |
| tout Immense | p99 < 5 ms, max < 8 ms | 8,04 ms, 10,75 ms avant le même changement (-61 % et -32 % sur machine virtuelle) | à remesurer |
| snapshot Immense (hors tick) | < 1,5 ms | 2,4 à 2,7 ms | à améliorer |
| somme de contrôle Immense | < 0,5 ms | 0,85 ms avant la lecture par 8 octets (-53 % sur machine virtuelle) | à remesurer |
| image de rendu (natif, Équilibré) | < 8 ms | à mesurer par l'utilisateur avec `--bench-graphics` | ouvert |
| réseau 150 ms, 5 % de perte | arrêts < 20 %, plus longue attente < 500 ms | 1,9 à 2,0 %, 550 à 567 ms | arrêts tenus, attente au-dessus |
| réseau, toutes lignes | aucune désynchronisation, aucune commande sans effet après 6 s, 150 paquets/s au plus sur `bon` | 0, 0, 125 à 133 | tenu |

### Cibles de draw calls par image (web)

Moyenne / maximum par image. Les deux premières lignes sont contrôlées par la CI.

| Mesure | Départ | Cible | Mesuré | État |
| --- | --- | --- | --- | --- |
| draw calls, accueil et réglages | 56,1 à 103,3 / 84 à 114 | 5 / 5 | 3,0 / 3 | tenu |
| draw calls, en partie | 69,4 à 195,8 / 75 à 213 | 10 / 15 | 5,0 à 7,6 / 5 à 9 | tenu |
| changements de texture, accueil et réglages, moyenne | 57,1 à 104,3 | 6 | 4,0 | tenu |
| changements de texture, partie de 4 bots, moyenne | 199,0 | 10 | 7,2 | tenu |

### Optimisations priorisées par gain estimé

La page de textures unique, le regroupement de l'interface et du texte, les particules dans le même lot, l'eau au repos sautée et la voie rapide sans renvoi, proposés ici auparavant, sont faits ; leurs gains sont dans les sections ci-dessus. Ce qui reste, par gain estimé :

1. Sons sur le web : tous sont décodés d'un coup, 85 à 93 ms dans une seule image. Piste : en décoder quelques-uns par image, ou au moment où ils servent.
2. Départ d'une partie : le terrain est peint deux fois, dans les deux premières images, 4 à 7 ms chacune en natif et 9 à 12 ms sur le web. Piste : garder la première peinture.
3. Somme de contrôle et snapshot Immense : la somme lit 8 octets à la fois (-53 % sur machine virtuelle) ; si 0,5 ms n'est pas tenu sur l'Apple M4, la calculer par chunk modifié et combiner. En ligne, le snapshot (2,5 ms) n'est produit que pour une réparation.
4. Bots : la réflexion est étalée, 3,4 ms au pire sur Immense (tableau "Bots : coût d'un appel"). Reste la copie de `Game` en un seul appel, 1 à 2,5 ms.
5. Terrain : 10 chunks en moyenne restent actifs dans une partie où presque rien ne bouge. Piste : trouver ce qui les réveille.
6. Envoi du terrain : fusionner les rectangles modifiés (114 au plus dans "tout" sur Immense) quand ils couvrent plus de la moitié de la carte.
7. Connexion : 1,2 s sans aucune latence. Piste : mesurer chaque étape de la négociation WebRTC.
