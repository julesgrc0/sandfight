# Sand Fight

Jeu d'artillerie 2D au tour par tour sur une simulation de sable, en pixel art et en pair-à-pair. Rust + raylib, pour le Web (wasm), macOS, Windows et Linux.

- Architecture et mécanismes : [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- Performances (rapport et objectifs) : [docs/PERF.md](docs/PERF.md)
- Assets : [docs/ASSETS.md](docs/ASSETS.md)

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
| `cargo xtask web --release` | construit le wasm dans target/web-dist |
| `cargo xtask site` | construit le wasm et le site, à tester avec `bun run preview` dans web/ |
| `cargo xtask ci` | lance les contrôles de l'intégration continue |
| `cargo test --workspace` | lance tous les tests |
| `cargo bench -p sf-sim` | benchmarks de la simulation |

## Site web

Le site est publié sur GitHub Pages : `https://<owner>.github.io/<repo>/`. Il est reconstruit à chaque modification sur main et à chaque release (workflow `pages`).

- macOS et Linux : `curl -fsSL https://<owner>.github.io/<repo>/sh | sh`
- Windows : `irm https://<owner>.github.io/<repo>/ps.txt | iex`
- `cargo xtask site --release` construit le jeu web et le site dans `web/build` ; `BASE_PATH`, `PUBLIC_SITE_URL` et `PUBLIC_GITHUB_REPO` règlent le chemin de base et les liens.
- Crédits des ressources open source : page `https://<owner>.github.io/<repo>/credits`, données dans `web/src/lib/credits.ts`.
- Réglage à faire par le propriétaire : Settings > Pages > Source = GitHub Actions.
- Sur téléphone, la page de jeu demande la rotation en portrait, ouvre le clavier dans les champs de texte et cache la manette à l'écran devant une manette ou un clavier (voir ARCHITECTURE).
- Contrôle de la page avec le vrai jeu : `cargo xtask site --release`, puis dans web/ `bun run preview`, `bun run test:e2e` et `bun run test:stage` (la CI les lance ; navigateur : `bunx playwright install --with-deps chromium`).

## Rejoindre une partie

- Code : l'hôte affiche un code de six caractères ; dans En ligne puis "Rejoindre", saisissez-le (minuscules et espaces acceptés).
- Lien : "Copier le lien" donne `sf://join/CODE` sur ordinateur et `#join=CODE` sur le web ; le coller dans "Rejoindre" fonctionne, et ouvrir le lien lance le jeu et rejoint directement. Un second lancement démarre une nouvelle instance qui rejoint.
- Serveur de signalisation : `SF_SIGNAL=hote:port` sur ordinateur, ou `?signal=hote:port` dans l'adresse de la page web, remplace le serveur public ; le lien copié porte alors `?s=` ou `&s=` avec ce serveur.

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
