# Sand Fight - Plan de réalisation

Plan maître. Chaque lot de travail a un plan d'implémentation détaillé (tâches TDD, interfaces, tests) dans `docs/superpowers/plans/`, exécuté par des sous-agents. Conception : `docs/DESIGN.md`.

## Méthode

- Boucle continue : dev, tests, dev, audit de performances, optimisation, puis on recommence.
- Plusieurs sous-agents en parallèle sur des crates disjointes ; chacun travaille en TDD, ne touche que ses fichiers et committe ses propres chemins.
- Revue de code après chaque lot, corrections avant le lot suivant.
- Chaque passe met à jour `docs/PERF.md` et la section Etat ci-dessous.

## Phase 0 - Environnement

- Toolchain Rust 1.100.1 épinglée, cible wasm32-unknown-emscripten, emsdk dans `~/emsdk`.
- Dépôt git, workspace Cargo, lints, profils (dépendances optimisées en dev, release LTO, profiling, web).
- Skills Claude Code du projet dans `.claude/skills/` (build, web, perfs).
- CI GitHub Actions multi-plateforme.

Critère : `cargo xtask ci` passe en local.

## Phase 1 - Fondations (en parallèle)

| Lot | Contenu | Plan |
|---|---|---|
| 1A Simulation | sf-core et sf-sim complets, benchmarks | `2026-12-13-01-sim-core.md` |
| 1B Réseau | sf-net (codes, liens, fragmentation, transport mémoire, signalisation PeerJS) et sf-signal | `2026-12-13-02-net-core.md` |
| 1C Assets | sf-assets : format de sprites, sprites originaux, synthèse sonore, polices | `2026-12-13-03-assets.md` |
| 1D Socle app et web | sf-app minimal natif et web, xtask web et serve, page HTML, test de fumée Playwright | `2026-12-13-04-app-web.md` |

Critère : bac à sable minimal (peindre et voir la simulation) en natif et dans le navigateur.

## Phase 2 - Bac à sable jouable

- Rendu de la grille par rectangles sales, caméra, palette de matériaux, pinceau, UI raygui stylée.
- Ecran bac à sable complet : tous les matériaux, explosions au clic, compteurs de performance (F3).

Critère : 60 images/s en natif et sur le web avec une grille 640x360 active.

## Phase 3 - Règles du jeu et mode local

- sf-game : unités, physique, armes, projectiles, tours, vent, caisses, dégâts, manches, mort subite, bots.
- sf-app : HUD de combat, choix d'arme, visée, construction locale (hot-seat), largage par avion, écrans de fin.

Critère : match local complet à 2-4 joueurs, et match bot contre bot de bout en bout en test.

## Phase 4 - Multijoueur P2P

- Backend WebRTC natif (webrtc-rs) et backend navigateur (`web/sf_net.js`).
- sf-session : lobby, construction en ligne, lockstep, checksums, resync, départs.
- UI : héberger (réglages, code, lien), rejoindre (code), salon.
- Liens sf:// : Windows, Linux, macOS (bundle), web (#join=).

Critère : partie natif contre navigateur via 0.peerjs.com, et test d'intégration local via sf-signal.

## Phase 5 - Passe de tests

Cas limites (Review Focus des plans), tests de propriétés supplémentaires, endurance par bots, déterminisme natif contre wasm, Playwright.

## Phase 6 - Audit de performances

Profils natif et web, benchmarks, compteurs ; rapport dans `docs/PERF.md` avec les points chauds.

## Phase 7 - Optimisation

Pistes : parallélisme en damier (natif), traitement par mots, couleurs en shader (lave et feu animés sans téléversement), téléversements groupés, moins d'allocations, taille du wasm.

## Phase 8 - Finition et packaging

Effets (secousses, particules, sons), options (volume, plein écran, échelle), accessibilité (daltonisme, taille du texte), packaging (bundle macOS, zip Windows, AppImage Linux, site web statique), image Docker de sf-signal.

## Ensuite, en boucle

Tests, audit, optimisation, nouvelles armes et matériaux, mobile (iOS et Android : tactile, build), jusqu'à l'arrêt demandé.

## Etat

| Date | Phase | Etat |
|---|---|---|
| 2026-12-13 | 0 | fait |
| 2026-12-14 | sim, jeu, app web | fait |
| 2026-12-15 | armes, bots, session, WebRTC, partie locale | fait |
| 2026-12-15 | jeu en ligne (plan 11) | en cours |
| 2026-12-15 | Escape, site web, installation (plan 12) | fait |
| 2026-12-15 | GitHub Pages et téléchargements directs (plan 13) | fait |
