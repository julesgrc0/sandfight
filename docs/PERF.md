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
| Animations | oui | oui | oui | oui |
| Secousses | non | oui | oui | oui |
| Particules (par explosion, plafond) | aucune | 12, 200 | 32, 600 | 80, 2000 |
| Éclairage des explosions | non | non | non | oui |
| Brouillard animé | non | oui | oui | oui |
| Terrain | 30 Hz | chaque image | chaque image | chaque image |

La synchro verticale (native, oui par défaut) et l'affichage des performances ne dépendent pas du préréglage.

Mesures : `sandfight --bench-graphics 20` (natif, release, Apple M4, fenêtre 1280x720 Retina, partie de 4 bots moyens sur Immense, graine 7, 1 s d'échauffement exclue puis 20 s de combat par ligne ; résultats aussi écrits dans bench-graphics.json). Mode libre : limite illimitée, sans synchro verticale (coût de rendu seul). Mode limite : limite du préréglage, sans synchro verticale.

| Préréglage | Libre : image moy. (ms) | Libre : p99 / max (ms) | Limite : images/s | Limite : image moy. (ms) | Simulation (ms/tick) | Envoi texture (ms) | Particules max |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Économie | 0,68 | 1,89 / 7,03 | 29,1 | 34,3 | 0,03 | 0,02 | 0 |
| Équilibré | 0,66 | 1,76 / 6,52 | 55,1 | 18,2 | 0,03 | 0,02 | 60 |
| Qualité (avec lumière) | 1,22 | 2,86 / 7,03 | 104,1 | 9,6 | 0,04 | 0,01 | 160 |
| Ultra | 1,21 | 2,77 / 6,48 | 803 | 1,24 | 0,03 | 0,00 | 400 |

Coût de chaque option, à partir de Équilibré en mode libre (image moyenne) : base 0,66 ms ; interpolation 0,66 ms (gratuite) ; particules au maximum 0,67 ms (gratuites, 400 grains) ; sans particules 0,67 ms ; terrain à 30 Hz 0,66 ms (même moyenne, mais image maximale 2,9 ms au lieu de 5,7 ms) ; lumière des explosions 1,24 ms (+0,58 ms, presque le double). Seule la lumière coûte réellement : elle est donc réservée à Ultra (Qualité l'avait avant cette mesure). Une seconde passe après ce changement (interrompue : la session graphique a disparu) a donné 0,77 ms pour Qualité sans lumière. L'option Animations et le brouillard animé n'ont pas été isolés (le brouillard n'existe que pendant la construction, absente d'une partie de bots) ; Économie et Équilibré sont indiscernables en libre (0,68 et 0,66 ms), le gain d'Économie vient de la limite à 30 images/s (charge par seconde moitié moindre) et du terrain à 30 Hz.

Avec synchro verticale (écran 60 Hz de cette machine) : Économie 29 images/s, Équilibré 57, Qualité 111 en limite 120, Ultra 94, image maximale 9 à 18 ms. Simulation : 0,02 à 0,04 ms par tick, soit moins de 0,3 % du budget de 16,7 ms, quel que soit le préréglage.

Les chiffres de ce tableau précèdent le ressort de suivi de la caméra et Animations activé en Économie ; le banc n'a pas pu être relancé après ces changements (GLFW : Failed to determine Monitor to center Window, puis Failed to initialize platform : aucune fenêtre ne s'ouvre dans cette session).

Vérifications automatiques du même banc : la somme de contrôle du monde au tick 600 est identique pour toutes les parties du banc (préréglages, modes et variantes), et un test d'intégration (crates/sf-app/tests/determinism.rs) montre le même monde pour des pas d'image de 1/30 à 1/240 s. Les fondus et animations durent la même chose à 30 et 144 images/s à 1 % près (zoom de caméra 0,118 s contre 0,115 s, traînée de barre 1,661 s contre 1,669 s). Caméra : sauts (pas supérieur à 4 px et à 3 fois la vitesse médiane) de 9 à 139 par partie ; en Économie le pas maximal est de 542 px car, sans animations, la caméra se téléporte sur sa cible (comportement voulu) ; en Équilibré et Qualité à 55 et 104 images/s des pas de 41 à 82 px par image apparaissent lors des changements de cible du suivi.
