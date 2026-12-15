# Sand Fight

Jeu d'artillerie 2D au tour par tour sur une simulation de sable, en pixel art et en pair-à-pair. Rust + raylib, pour le Web (wasm), macOS, Windows et Linux.

- Conception : [docs/DESIGN.md](docs/DESIGN.md)
- Plan de réalisation : [docs/PLAN.md](docs/PLAN.md)
- Mesures de performance : [docs/PERF.md](docs/PERF.md)

## Structure

| Dossier | Contenu |
|---|---|
| `crates/sf-core` | maths déterministes (virgule fixe, angles, hash, RNG) |
| `crates/sf-sim` | simulation de matériaux par chunks |
| `crates/sf-game` | règles du jeu |
| `crates/sf-net` | transport pair-à-pair et signalisation |
| `crates/sf-session` | lobby, construction, lockstep |
| `crates/sf-assets` | sprites, sons, polices |
| `crates/sf-app` | le jeu (raylib) |
| `crates/sf-signal` | serveur de signalisation compatible PeerJS |
| `xtask` | tâches de développement |

## Commandes

| Commande | Effet |
|---|---|
| `cargo run -p sf-app` | lance le jeu natif |
| `cargo run -p sf-app --release` | lance le bac à sable natif en mode optimisé |
| `cargo xtask web --release` | construit la version web dans target/web-dist |
| `cargo xtask serve` | sert la version web en local |
| `cargo xtask ci` | lance les contrôles de l'intégration continue |
| `cargo test --workspace` | lance tous les tests |
| `cargo bench -p sf-sim` | benchmarks de la simulation |

## Commandes de combat

| Action | Touches |
|---|---|
| Marcher | flèches gauche et droite, ou A et D |
| Viser | flèches haut et bas, ou W et S |
| Sauter | Entrée |
| Saut arrière | Q ou Retour arrière |
| Tirer, charger la puissance | Espace (maintenu puis relâché) |
| Visée précise | Maj maintenu |
| Durée de la mèche | touches 1 à 5 |
| Choisir une arme | Tab ou clic droit, puis clic sur une carte |
| Cibler (frappe aérienne) | clic gauche sur la carte |
| Déplacer la caméra | glisser avec le bouton droit |
| Zoom | molette |
| Pause | Échap |
