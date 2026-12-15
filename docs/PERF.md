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
| bot_plan_turn | 970 us | < 20 ms |
| World::step Petite 320x180, sable / liquides | 0,167 / 0,351 ms | indicatif |
| World::step Moyenne 480x270, sable / liquides | 0,360 / 0,763 ms | indicatif |
| World::step Grande 640x360, sable / liquides | 0,641 / 1,335 ms | indicatif |
| World::step Immense 960x540, sable / liquides | 1,447 / 2,823 ms | objectifs 1,2 / 2,0 ms non atteints |
| World::step Immense, repos | 0,003 ms | indicatif |
| Game::step, partie de 4x4 unités sur Immense, pire tick | 0,343 ms | indicatif |
| World::checksum / snapshot Immense | 0,507 / 0,961 ms | indicatif |
| Game::save Immense | 1,111 ms, 888 281 octets | indicatif |
| MatchStart Immense, terrain plein | 236 989 octets | indicatif |
| Frame sans entrée / avec bouton et commande | 6 / 8 octets | indicatif |
| Resync Immense, partie neuve avec poudre | 473 202 octets | indicatif |
| Connexion d'un hôte et de deux joueurs en local | 1,26 s | indicatif |
| sandfight.wasm | 1 013 820 octets | mesuré |
| Build web, cible nettoyée / cache partiel | 10,6 / 17,0 s | mesuré |

Le coût du step est proportionnel à la surface en mouvement. Le temps d'image d'un combat de 4 bots avec rendu et la grille Immense entièrement sale se mesurent à la main avec F3.

## Réglages graphiques

Seuls le rendu et la cadence varient ; la simulation reste à 60 ticks/s pour tous les préréglages.

| Option | Économie | Équilibré (défaut) | Qualité | Ultra |
| --- | --- | --- | --- | --- |
| Limite d'images (natif / web) | 30 / 30 | 60 / Écran | 120 / Écran | Illimitée / Écran |
| Interpolation | non | non | oui | oui |
| Animations | non | oui | oui | oui |
| Secousses | non | oui | oui | oui |
| Particules (par explosion, plafond) | aucune | 12, 200 | 32, 600 | 80, 2000 |
| Éclairage des explosions | non | non | oui | oui |
| Brouillard animé | non | oui | oui | oui |
| Terrain | 30 Hz | chaque image | chaque image | chaque image |

La synchro verticale (native, oui par défaut) et l'affichage des performances ne dépendent pas du préréglage.

Coût de chaque option : non mesuré. Aucune mesure n'a pu être faite sans pilotage de l'interface (partie de 4 bots sur Immense, F3 en combat) ; la procédure est : lancer cargo run --release, créer une partie locale de 4 bots sur Immense, ouvrir Réglages > Performances, choisir un préréglage puis lire les lignes Images/s, Image et Simulation de l'incrustation F3.
