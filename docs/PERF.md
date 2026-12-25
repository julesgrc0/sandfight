# Performances

## Rapport

### Méthode

Machine : Apple M4, release, exécution native pour la simulation et le réseau ; Chromium headless (SwiftShader, 1280x720) pour le web. Graine 1 pour les scénarios de stress, graine 7 pour la partie web `?stress`.

Commandes :

- `cargo run --release -p sf-game --example stress` : scénarios de stress de la simulation, tailles Moyenne et Immense (options `--size`, `--scenario`, `--ticks`, `--repeat`).
- `cargo xtask net-stress --real --repeat 4` : délais, blocages et débit d'une partie à 4 sous huit conditions réseau, sur le modèle en mémoire et sur la vraie pile WebRTC.
- `cargo xtask site --release`, puis servir le dossier `web/build` tel quel sur le port 4173 avec un serveur statique (le `bun run preview` de SvelteKit a servi un ancien wasm pendant ces mesures : vérifier que la taille de `/game/sandfight.wasm` servie est celle de `web/build/game/sandfight.wasm`), puis `bun scripts/draw-calls.ts` dans `web/` : draw calls WebGL réels par image (variables `STRESS_SECONDS`, `MENU_SECONDS`, `WARMUP_FRAMES`, `E2E_URL`, `SHOTS_DIR`). Le script enveloppe drawArrays, drawElements, bindTexture et useProgram avant le chargement du wasm.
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

### Mer simulée jusqu'aux bords

Carte Immense (île 1280x648, grille 1600x648 après le changement), machine virtuelle Linux 4 coeurs (non comparable au tableau Apple M4 ci-dessus), rien d'autre lancé, ancien et nouveau binaire alternés 3 fois. Le bassin, les explosions et les réactions du scénario se limitent à la zone jouable, pour une charge comparable à celle d'avant la mer.

Scénario "tout" (`cargo build --release -p sf-game --example stress`, puis `target/release/examples/stress --size Immense --scenario tout --repeat 1`), ms par tick.

| Version | Moy. par passe | Moy. médiane |
| --- | --- | --- |
| avant (mer peinte) | 6,263 / 6,958 / 5,223 | 6,263 |
| après (mer simulée) | 7,628 / 5,857 / 7,245 | 7,245 |

La médiane augmente de 16 % (12 % en moyenne des 3 passes) ; les passes se chevauchent, la machine est bruitée. Cellules bougées au maximum : 201 778 avant, 204 990 après ; cellules visitées : 829 440 puis 1 036 800 ; snapshot : 2,96 puis 3,31 Mo.

Partie de bots sur Immense, 3 passes alternées, moyenne par tick : 0,169 ms avant, 0,221 ms après (+31 %).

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

Un hôte et trois clients, une entrée datée toutes les 10 images, quatre passages de 50 s par ligne (douze pour `moyen` et `un-lent`), sur une machine virtuelle Linux à 4 coeurs. Les conditions de chaque profil et les deux réseaux sont décrits dans `docs/ARCHITECTURE.md`, "Réseau d'essai". "Délai" : temps entre l'envoi d'une entrée et son application chez celui qui l'a envoyée. "> 6 s" : entrées encore sans effet après 6 s. "Bloqué" : part du temps où un client attend au moins 50 ms. "Plus long" : plus longue attente d'affilée. "Retard max" : images de retard d'un client sur l'hôte. "Reprise" : temps pour rattraper l'hôte après une coupure. Paquets et octets : tout ce que l'hôte échange.

| Profil | Pile | Délai moy / p95 / max | > 6 s | Bloqué | Plus long | Retard max | Reprise | Paquets/s | Octets/s | État |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| local | modèle | 0 / 0 / 0 ms | 0 | 0,0 % | 0 ms | 0 | - | 345 | 33440 | ok |
| local | réelle | 31 / 34 / 34 ms | 0 | 0,0 % | 17 ms | 2 | - | 352 | 34854 | ok |
| bon | modèle | 133 / 134 / 134 ms | 0 | 0,1 % | 50 ms | 4 | - | 345 | 33474 | ok |
| bon | réelle | 133 / 134 / 134 ms | 0 | 0,2 % | 53 ms | 6 | - | 353 | 34896 | ok |
| moyen | modèle | 285 / 800 / 5967 ms | 0 | 21,1 % | 3116 ms | 198 | - | 367 | 35781 | ok |
| moyen | réelle | 264 / 833 / 5384 ms | 1 | 22,1 % | 1150 ms | 80 | - | 375 | 37198 | ok |
| mauvais | modèle | 1444 / 4250 / 5983 ms | 17 | 72,5 % | 3350 ms | 229 | - | 428 | 43111 | ok |
| mauvais | réelle | 1453 / 5600 / 5967 ms | 18 | 71,9 % | 5300 ms | 350 | - | 428 | 43718 | ok |
| un-lent | modèle | 632 / 2016 / 5966 ms | 11 | 24,5 % | 3350 ms | 221 | - | 369 | 36323 | ok |
| un-lent | réelle | 706 / 3434 / 6000 ms | 4 | 24,2 % | 3317 ms | 233 | - | 372 | 37324 | ok |
| rafales | modèle | 179 / 400 / 1234 ms | 0 | 6,0 % | 1200 ms | 88 | - | 349 | 33978 | ok |
| rafales | réelle | 176 / 300 / 5400 ms | 0 | 7,2 % | 1150 ms | 86 | - | 357 | 35461 | ok |
| coupure | modèle | 133 / 134 / 134 ms | 0 | 2,1 % | 3050 ms | 187 | 533 ms | 344 | 33471 | ok |
| coupure | réelle | 263 / 1417 / 3083 ms | 0 | 2,2 % | 3050 ms | 187 | 534 ms | 350 | 34828 | ok |
| arrivee | modèle | 133 / 134 / 134 ms | 0 | 5,3 % | 7850 ms | 472 | 4483 ms | 347 | 35266 | ok |
| arrivee | réelle | 134 / 134 / 200 ms | 0 | 5,1 % | 7607 ms | 458 | 4234 ms | 339 | 35463 | ok |

Constats :

- Sans perte, personne n'attend, mais le joueur actif qui n'est pas l'hôte voit ses commandes un aller-retour plus tard (133 ms à 50 ms de latence).
- Les pertes font tout le blocage : le canal est fiable et ordonné, donc un paquet perdu retient les suivants, une seconde au moins quand la retransmission rapide ne suffit pas. Un client attend un cinquième du temps à 50 ms et 2 % de pertes, les trois quarts à 150 ms et 5 %.
- Un joueur mal connecté ne ralentit que lui : avec un seul lien `mauvais` sur trois (`un-lent`), la part bloquée est le tiers de celle de `mauvais`.
- Aucune désynchronisation. À 150 ms et 5 % de pertes, 17 ou 18 entrées dépassent 6 s.
- Le modèle en mémoire suit la vraie pile à 3 % près sur les paquets et à 1,5 point près sur la part bloquée. Le délai moyen dépend de quelques longues attentes : il varie de plus de 50 % entre deux séries de quatre passages et concorde à 10 % près sur douze. Pour comparer deux versions du protocole, regarder d'abord "Bloqué".

### Draw calls web mesurés

Chromium headless, 1280x720, 120 images d'échauffement exclues. Compteurs : drawArrays, drawElements (et instanciés), bindTexture, useProgram, par image. L'accueil et le menu Jouer sont mesurés sur 6 s, la partie sur 30 s.

| Scénario | Draw calls moy. / p95 / max | Changements de texture moy. / p95 / max | Programmes moy. / max |
| --- | --- | --- | --- |
| accueil | 38,7 / 39 / 39 | 39,7 / 40 / 40 | 2 / 2 |
| menu Jouer | 43,5 / 46 / 46 | 44,5 / 47 / 47 | 2 / 2 |
| partie de 4 bots (`?stress`, Immense, 4 unités chacun) | 202,1 / 212 / 214 | 204,1 / 214 / 216 | 5 / 5 |

Les captures sont dans `.superpowers/shots/PERF/` du worktree (non versionné). La partie `?stress` lance directement un match de 4 bots forts sur Immense, sans passer par les menus. Le détail par catégorie (monde, décor, unités, effets, particules, HUD, texte) n'est disponible que dans F3 et dans `--bench-graphics`.

Constat : une image de menu coûte déjà 39 à 44 draw calls et autant de changements de texture, pour un écran presque statique ; en partie, il y a un peu plus de changements de texture (204) que de draw calls (202), signe que chaque appel change de texture et que le lot rlgl est vidé à chaque fois. La mesure précédente (61 en partie) datait d'avant le décor, les bâtiments et la météo.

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

### Bots : coût d'un appel

Machine : Intel Xeon 2,30 GHz, 4 coeurs, 16 Gio, Linux 6.18, natif en release, au repos (charge inférieure à 1). Scénario : 16 parties sur Immense, 4 joueurs de 4 unités, 40 tours au plus, caisses fréquentes, mort subite au tour 4 ou 20, eau, lave, acide, sable, clones, bombes atomiques, retraite de 10 s ; 323 963 appels de `Bot::input` par passe, deux passes.

| Mesure | p99 | p99,9 | max | Limite |
| --- | --- | --- | --- | --- |
| `Bot::input`, passe 1 | 3,2 ms | 9,1 ms | 25,1 ms | 40 ms |
| `Bot::input`, passe 2 | 2,5 ms | 8,1 ms | 28,4 ms | 40 ms |
| Copie de `Game` (la prévision en fait deux au départ) | 1,5 ms | 1,9 ms | 2,0 ms | indicatif |

La prévision simule 40 ticks au plus par appel. Sur le web (2 à 3 fois plus lent) le pire cas est estimé à 50 à 85 ms ; il n'est pas mesuré dans un navigateur.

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
| mapgen::generate Immense 1280x648 (64 graines, 2 et 4 joueurs, release), mesuré dans le conteneur cloud, environ 3 fois plus lent que la machine de référence | 612 ms en moyenne (95 % des cartes sous 1 281 ms, maximum 2 176 ms, 2 184 ms avec Game::new) ; l'ancien générateur, sans caves en profondeur, y prenait 124 ms | < 2 500 ms au pire dans ce conteneur |
| mapgen::generate Moyenne 640x324 (64 graines, 2 et 4 joueurs, release), même conteneur | 111 ms en moyenne (95 % des cartes sous 263 ms, maximum 395 ms, 398 ms avec Game::new) | < 500 ms au pire dans ce conteneur |
| Game::new Moyenne / Immense | 0,30 / 1,2 ms | indicatif |
| Game::save Immense | 1,111 ms, 888 281 octets | indicatif |
| MatchStart Immense, terrain plein | 236 989 octets | indicatif |
| Frame sans entrée / avec bouton et commande | 6 / 8 octets | indicatif |
| Resync Immense, partie neuve avec poudre | 473 202 octets | indicatif |
| Connexion d'un hôte et de deux joueurs en local | 1,26 s | indicatif |
| sandfight.wasm | 2 061 763 octets | mesuré |
| sandfight.js et sandfight.wasm, gzip | 918 576 octets | 922 547 octets (`docs/perf-budgets.json`, +1 % toléré) |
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

## Objectifs d'amélioration

### Budgets par scénario

Budgets natifs sur la machine de référence ; les budgets web sont le double.

| Scénario | Budget par tick | Mesure actuelle | État |
| --- | --- | --- | --- |
| explosions, réactions, avions, partie de bots (Moyenne et Immense) | p99 < 0,5 ms | p99 0,10 à 0,19 ms | tenu |
| déluge Moyenne | p99 < 2 ms | 1,18 ms | tenu |
| déluge Immense | p99 < 3 ms, max < 6 ms | 4,45 ms, 5,66 ms | à améliorer |
| tout Immense | p99 < 5 ms, max < 8 ms | 8,04 ms, 10,75 ms | à améliorer |
| snapshot Immense (hors tick) | < 1,5 ms | 2,4 à 2,7 ms | à améliorer |
| somme de contrôle Immense | < 0,5 ms | 0,85 ms avant la lecture par 8 octets (-53 % sur machine virtuelle) | à remesurer |
| image de rendu (natif, Équilibré) | < 8 ms | à mesurer par l'utilisateur avec `--bench-graphics` | ouvert |
| réseau 150 ms, 5 % de perte | arrêts < 20 %, plus longue attente < 500 ms | 77 %, 1056 ms (le pair attend les entrées de tous avant d'avancer ; arrêts dès 50 ms) | à améliorer |
| réseau, toutes lignes | aucune désynchronisation | 0 | tenu |

### Cibles de draw calls par image (web)

| Scénario | Draw calls | Changements de texture | Programmes |
| --- | --- | --- | --- |
| accueil | 39 -> 12 ou moins | 40 -> 6 ou moins | 2 |
| partie de 4 bots | 202 -> 25 ou moins | 204 -> 10 ou moins | 5 -> 3 |

### Optimisations priorisées par gain estimé

Les gains sont des estimations à vérifier avec `web/scripts/draw-calls.ts` après chaque étape.

1. Atlas unique pour les sprites, la police et les icônes : le plus gros poste. Il supprime la plupart des 204 changements de texture de la partie (cible 10) et permet au lot rlgl de regrouper les unités, les textes et le HUD. Calcul sur une capture des appels WebGL de la version précédente, pas encore essayé : dans le même ordre de dessin, la partie passerait de 188 à 5 draw calls et l'accueil de 37 à 3.
2. Regroupement du HUD et du texte : dessiner tous les rectangles du HUD d'abord, puis tous les textes, au lieu de les entrelacer par panneau ; gain estimé de 8 à 12 draw calls par image, sans effet sur la simulation.
3. Menu et fond : mettre le menu fixe dans une seule texture mise à jour seulement quand il change ; gain estimé de 15 à 20 draw calls par image sur l'accueil.
4. Particules en un seul lot trié par texture : gain de 3 à 6 draw calls pendant les explosions, plus avec les préréglages Qualité et Ultra.
5. Eau en simulation : le déluge Immense (202 604 cellules bougées au pire) est le seul scénario au-dessus du budget ; piste : sauter les passes sur les chunks d'eau déjà au niveau, et traiter l'eau par lignes plutôt que par cellule. Gain estimé de 30 à 50 % sur le p99 du déluge.
6. Snapshot et somme de contrôle Immense : la somme lit maintenant 8 octets à la fois (-53 % sur machine virtuelle) ; si l'objectif de 0,5 ms n'est pas tenu sur l'Apple M4, la calculer sur les chunks marqués sales et la combiner. Ne produire le snapshot que sur demande de resynchronisation.
7. Réseau : chaque paquet perdu retient tous les suivants sur le canal fiable et ordonné ; piste : un second canal sans retransmission pour les entrées et les ticks, chaque message répétant ce qui n'est pas encore confirmé. Cible : bloqué sous 5 % à 150 ms et 5 % de pertes, aucune entrée au-delà de 6 s.
8. Envoi de texture du terrain : n'envoyer que les rectangles sales fusionnés (jusqu'à 114 rectangles en "tout" Immense) en un seul upload quand ils couvrent plus de la moitié de la carte.
