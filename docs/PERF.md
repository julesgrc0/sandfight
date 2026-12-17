# Performances de la simulation

## Objectifs et budgets

Budgets natifs (DESIGN.md section 11), machine de référence Apple M4 ; les budgets web sont x2.

| Mesure | Budget natif |
|---|---|
| World::step, pire cas de mouvement sur 640x360 | < 4 ms |
| World::step, terrain au repos sur 640x360 | < 0,2 ms |
| bot_plan_turn | < 20 ms |

## Méthode

Machine : Apple M4, profil bench de cargo (release), exécution native.

- `cargo bench -p sf-sim --bench sim -- --warm-up-time 1 --measurement-time 3` : bancs criterion de la simulation (step, explosion, snapshot, checksum).
- `cargo bench -p sf-game --bench bot -- --warm-up-time 1 --measurement-time 3` : planification des bots.
- `cargo run --release -p sf-game --example mapgen_timing` : generate puis Game::new pour 64 graines (1 à 64), les quatre tailles, 2 et 4 joueurs : moyenne, p95, maximum et graine du maximum.
- `cargo test --release -p sf-game --test island -- --ignored --nocapture` : durée moyenne de mapgen::generate en Immense sur 20 graines.
- `cargo run --release -p sf-sim --example perf_audit` : World::step par taille de carte et par scène (repos, sable, liquides), 120 ticks depuis l'état initial.
- `cargo run --release -p sf-session --example perf_audit` : tailles des messages réseau.
- `cargo test -p sf-net --features native-rtc --test rtc_native -- --nocapture --test-threads=1` : connexion d'un hôte et de deux joueurs (serveur sf-signal local, candidats hôte uniquement).
- `cargo xtask web --release` : taille du wasm et temps de build web.
- F3 dans l'application : fps, ms de simulation par tick, chunks actifs.
- Les mesures de step et d'explosion excluent le clonage du monde (iter_batched).

## Référence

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
| mapgen::generate Immense 1280x648 (moyenne de 64 graines, release) | 39,6 ms (maximum 49,2 ms, 51,2 ms avec Game::new), contre 22,5 ms sur l'ancienne Immense 960x540 | < 60 ms au pire |
| mapgen::generate Moyenne 640x324 (moyenne de 64 graines, release) | 8,9 ms (maximum 13,8 ms, 14,2 ms avec Game::new) | < 15 ms au pire |
| Game::new Moyenne / Immense | 0,30 / 1,2 ms | indicatif |
| Game::save Immense | 1,111 ms, 888 281 octets | indicatif |
| MatchStart Immense, terrain plein | 236 989 octets | indicatif |
| Frame sans entrée / avec bouton et commande | 6 / 8 octets | indicatif |
| Resync Immense, partie neuve avec poudre | 473 202 octets | indicatif |
| Connexion d'un hôte et de deux joueurs en local | 1,26 s | indicatif |
| sandfight.wasm | 1 013 820 octets | mesuré |
| Build web, cible nettoyée / cache partiel | 10,6 / 17,0 s | mesuré |

Le coût du step est proportionnel à la surface en mouvement. Le temps d'image d'un combat de 4 bots avec rendu et la grille Immense entièrement sale se mesurent à la main avec F3.

## Génération de carte

Nouvelles tailles (416x216, 640x324, 864x432, 1280x648), mesures de mapgen_timing sur 64 graines, release, Apple M4 : moyenne de generate Petite 3,6 ms, Moyenne 8,9 ms, Grande 16,5 ms, Immense 39,6 ms ; maxima Moyenne 14,2 ms et Immense 51,2 ms (generate + Game::new), budgets de 15 ms et 60 ms tenus. Sur une machine chargée par d'autres processus, certaines passes montent à 20 ms (Moyenne) et 100 ms (Immense) sur une graine isolée : relancer le banc au calme avant de conclure.

Mesures de `mapgen_timing` (release, Apple M4, graines 1 à 64) : generate + Game::new au pire cas, Petite 2,9 ms, Moyenne 6,5 ms, Grande 11,1 ms, Immense 28,1 ms, identiques à 2 et 4 joueurs ; budgets 15 ms (Moyenne) et 40 ms (Immense) tenus, avec un écart maximum / moyenne inférieur à 20 % : aucune graine n'est anormalement lente. Le blocage de 1 s relevé sur le web ne vient donc pas de mapgen::generate ni de Game::new. Avant le correctif des tunnels, la version précédente prenait 160 ms en Immense (boucle de liaisons sur toutes les paires d'ancres) : les liaisons ne tentent plus que les 4 plus proches voisines de chaque ancre et s'arrêtent dès que le réseau est relié.

## Réglages graphiques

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

Vérifications automatiques du même banc : la somme de contrôle du monde au tick 600 est identique pour toutes les parties du banc (préréglages, modes et variantes), et un test d'intégration (crates/sf-app/tests/determinism.rs) montre le même monde pour des pas d'image de 1/30 à 1/240 s. Les fondus et animations durent la même chose à 30 et 144 images/s à 1 % près (zoom de caméra 0,118 s contre 0,115 s, traînée de barre 1,661 s contre 1,669 s). Caméra : avec le ressort amorti et la vitesse plafonnée, le pas maximal par image tombe à 0,8 à 1,8 px en mode libre, 4,4 px à 111 images/s, 8,5 px à 57 images/s et 16,5 px à 29 images/s (contre 41 à 82 px avant). Le compteur de sauts (pas supérieur à 4 px et à 3 fois la vitesse médiane) monte à 97 à 286 en mode limite : la caméra est immobile la plupart du temps, la vitesse médiane est quasi nulle et le plancher de 4 px est franchi par tout déplacement normal à basse cadence ; seul le pas maximal reste significatif. Sans animations, la caméra se téléporte sur sa cible (184 px, comportement voulu).

## Fond animé des menus

Le monde de fond (320x180, généré, pluie de 2 grains par tick, 4000 grains au plus) est simulé à pas fixe de 60 Hz (30 Hz en Économie) et affiché en une texture mise à l'échelle entière. Mesure de la simulation seule (génération, pluie et `World::step`), release, Apple M4, 3000 ticks consécutifs : 0,043 ms par tick en moyenne, 0,21 ms au pire tick, génération initiale 0,76 ms ; une fois les 4000 grains posés et immobiles, les chunks s'endorment et le coût tombe à presque rien. Le coût de l'envoi de texture (rectangles sales seulement) s'ajoute au rendu ; `--bench-graphics` enregistre, sous la clé `menu` du rapport, l'image moyenne, p95, p99, max, le temps de `Backdrop::update` et de `Backdrop::draw` sur le menu principal, avec et sans fond, en Économie et Équilibré.

Mesures du 2026-12-16 avec `cargo run --release -p sf-app -- --bench-graphics 10` (Apple M4, fenêtre 1280x720, 10 s par mesure, menu principal) :

| Préréglage | Fond | Image moy. (ms) | p95 (ms) | p99 (ms) | Max (ms) | Update (ms) | Draw (ms) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Économie | avec | 0,303 | 0,534 | 0,908 | 2,459 | 0,003 | 0,006 |
| Économie | sans | 0,308 | 0,510 | 0,959 | 1,296 | - | - |
| Équilibré | avec | 0,306 | 0,539 | 0,940 | 1,467 | 0,005 | 0,006 |
| Équilibré | sans | 0,308 | 0,515 | 0,992 | 1,284 | - | - |

Le fond coûte environ 0,01 ms par image (update + draw), soit un écart dans le bruit de mesure ; seul un pic isolé (max 2,46 ms en Économie) apparaît avec le fond.

Carte vivante du fond : budget de mise à jour inférieur à 0,5 ms par tick en moyenne et de dessin inférieur à 1,5 ms en moyenne (natif, release). `Home::tick` (génération de carte, habitants, avions, caisse, reconstruction et World::step) mesuré par le test ignoré `home::tests::update_cost_stays_within_budget` en release sur Apple M4 pendant 90 s simulées : 0,0038 ms par tick en moyenne et 0,37 ms au pire. Le coût du dessin sera mesuré à l'intégration avec `--bench-graphics`.

## Site

Lighthouse (version 13, Chrome for Testing headless, préréglages desktop et mobile) sur l'accueil. Avant : production https://julesgrc0.github.io/sandfight/. Après : build local servi par bun run preview avec BASE_PATH=/sandfight (sans latence réseau, donc FCP et LCP plus bas par construction).

| Mesure | Avant desktop | Après desktop | Avant mobile | Après mobile |
| --- | --- | --- | --- | --- |
| Performance | 100 | 100 | 100 | 100 |
| Accessibilité | 100 | 100 | 100 | 100 |
| Bonnes pratiques | 100 | 100 | 100 | 100 |
| SEO | 100 | 100 | 100 | 100 |
| FCP / LCP | 0,4 s / 0,4 s | 0,2 s / 0,2 s | 1,0 s / 1,0 s | 0,6 s / 0,6 s |
| TBT | 70 ms | 0 ms | 0 ms | 0 ms |
| CLS | 0,007 | 0 | 0,056 | 0 |

Audits en échec avant : ressource bloquant le rendu (feuille de style), chaîne de dépendances réseau (CSS puis polices), cache (69 Kio, en-têtes imposés par GitHub Pages, non corrigeable côté site). Après : plus aucun audit sous 0,9. Le CLS mobile venait du remplacement de la police ; les polices sont désormais préchargées.

## Bots en 1 contre 1

Banc : cargo test -p sf-game --release --test bot_duels -- --ignored --nocapture (cartes générées en île, chaque niveau contre lui-même, 20 graines, tailles Small et Medium, jusqu'à la fin de la manche ou 60 tours). Mort de son propre fait : tir ou explosion de son camp, lave ou acide lancé par son camp, ou danger du terrain (eau, lave, chute, mine, bord) subi pendant son propre tour alors qu'il n'y était pas au début, ou après plus de 30 points de dégâts de feu sans en sortir. Une mort pendant l'introduction du tour adverse n'est jamais de son fait.

| Niveau / taille | Morts | De son fait avant | De son fait après | Tours avant | Tours après | Tours sans tir avant | Tours sans tir après |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Faible / Small | 22 puis 20 | 5 | 1 | 290 | 300 | 7 | 4 |
| Moyen / Small | 20 | 2 | 0 | 179 | 171 | 6 | 5 |
| Fort / Small | 20 | 1 | 0 | 113 | 95 | 4 | 3 |
| Faible / Medium | 22 | 9 | 1 | 253 | 264 | 6 | 10 |
| Moyen / Medium | 20 | 1 | 0 | 246 | 258 | 4 | 4 |
| Fort / Medium | 20 | 1 | 0 | 183 | 141 | 3 | 2 |
| Total | 124 puis 122 | 19 (15 %) | 2 (1,6 %) | 1264 | 1229 | 30 | 28 |

Noyades (mort de n'importe quelle origine) : 33 avant, 6 après. benches/bot.rs, bot_plan_turn (Fort) : 4,69 ms avant, 4,92 ms après (+5 %, limite 25 %).

## Décor de l'île

Bancs en release (ignorés par défaut) : cargo test --release -p sf-app --lib -- --ignored --nocapture advance_cost cave_wall_cost.

- Scenery::advance, 90 s simulées à 60 images par seconde, carte 960 x 540, 10 nuages proches, 6 lointains, 2 vols, 2 flotteurs et 4 avions : 0,0002 ms en moyenne, 0,0017 ms au pire (budget 0,05 ms).
- Paroi des grottes, envoi entier d'une carte Huge (960 x 540) : 0,785 ms sans paroi, 1,245 ms avec (écriture RGBA, lignes de ciel et remplacement), soit environ +0,46 ms, payés seulement aux envois entiers et aux rectangles sales.
- Dessin du décor : non mesuré (aucune fenêtre ne peut s'ouvrir dans l'environnement de travail) ; le banc graphique reste à lancer. Au pire environ 80 quads : 4 bandes, 3 damiers, 1 bande d'îles, 4 rectangles de mer, 32 reflets, 6 nuages lointains, 10 proches, une dizaine de bouffées, 14 oiseaux et 2 flotteurs.

## Lancement d'une partie et simulation au repos

Mesures en release, Apple M4, avant et après ce lot (aucune optimisation n'a été nécessaire : les budgets sont tenus, seul l'outillage de mesure est ajouté).

Natif, `cargo run --release -p sf-game --example match_start_timing` (graines 1 à 32, 2 et 4 joueurs, 1 à 3 bots), au pire cas de chaque taille, somme de generate + Game::new + Bot::new + premier Game::step :

| Taille | Total moyen | Total au pire | Budget |
| --- | --- | --- | --- |
| Petite | 4 à 7 ms | 15 ms | |
| Moyenne | 9,4 ms | 10,8 ms | 20 ms |
| Grande | 18 ms | 20 ms | |
| Immense | 41,5 ms | 46,3 ms | 60 ms |

Détail Immense : generate 39 ms en moyenne (44 à 53 ms au pire), Game::new 1,9 ms, premier step 1,8 ms, Bot::new moins de 0,01 ms. Une passe réalisée sous charge a montré 57 ms en Moyenne et 51 ms de generate : bruit de la machine, non reproduit sur deux passes calmes.

Web (Chromium headless, SwiftShader, 1280x720, Immense, 1 bot, 5 lancements), journal `?timings` de la console : grid create 1,3 à 1,6 ms, into_match 47 à 55 ms (world 42 à 50 ms, Game::new 4,4 à 5,0 ms, bots 0 ms), premier envoi de la texture 2,8 à 3,1 ms, set_seed 0,1 ms, Scenery::new 0 ms, open_sea_runs 0,7 à 1,3 ms, place_floaters 0 ms. La tâche longue observée au lancement dure 50 à 58 ms ; aucune étape ne dépasse 150 ms. Le blocage de 1 024 ms relevé auparavant n'a pas été reproduit dans cet environnement.

Au repos, `cargo run --release -p sf-game --example idle_step_timing` (ticks 180 à 1 200, 8 graines, via Game::step) : moyenne de 0,006 à 0,017 ms par tick (Immense 0,012 ms à 2 joueurs, 0,017 ms à 4), maximum 0,12 ms, 0 chunk éveillé sur toutes les tailles. Budget de 0,2 ms tenu ; la génération d'une île laisse déjà le monde stabilisé, aucune correction ni test de chunks éveillés n'est nécessaire.

Outillage : `sf_game::launch::match_start_steps` renvoie les étapes nommées avec une horloge injectée ; l'application journalise ses étapes (grid create, set skins, into_match et ses sous-étapes, first upload, scenery set_seed, scenery new, open_sea_runs, place_floaters) quand l'URL contient `?timings`, quand F3 est actif ou pendant le banc.
