# Sand Fight

Jeu d'artillerie 2D au tour par tour sur une simulation de sable, en pixel art et en pair-à-pair. Rust + raylib, pour le Web (wasm), macOS, Windows, Linux, Android et iOS.

- Architecture et mécanismes : [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- Performances (rapport et objectifs) : [docs/PERF.md](docs/PERF.md)
- Assets : [docs/ASSETS.md](docs/ASSETS.md)

## Installer et lancer

- Navigateur : [la page du jeu](https://julesgrc0.github.io/sandfight/play), sans rien installer.
- Téléchargements par système : [la page d'accueil](https://julesgrc0.github.io/sandfight/) propose les archives de la dernière publication (`sandfight-macos-arm64.tar.gz`, `sandfight-macos-x64.tar.gz`, `sandfight-linux-x64.tar.gz`, `sandfight-windows-x64.zip`) et, sur téléphone, `sandfight-android.apk`.
- macOS et Linux : `curl -fsSL https://julesgrc0.github.io/sandfight/sh | sh`
- Windows : `irm https://julesgrc0.github.io/sandfight/ps.txt | iex`
- Android et iOS : voir [Android et iOS](#android-et-ios).
- Depuis les sources : Rust (version de `rust-toolchain.toml`), puis `cargo run -p sf-app --release`.

## Contribuer

Règles de travail, de commentaires et de caractères : [CLAUDE.md](CLAUDE.md). Avant un commit : `cargo fmt --all` puis `cargo xtask ci`. Un nouveau test d'intégration est un module de `tests/suite/` de sa crate (`crates/sf-app/src/suite/` pour `sf-app`). Une pull request lance Linux et le web ; une étiquette (`linux`, `windows`, `macos`, `android`, `ios`) lance un passage de ce système.

## Structure

| Dossier | Contenu |
|---|---|
| `crates/sf-core` | maths déterministes (virgule fixe, angles, hash, RNG) |
| `crates/sf-profile` | points de mesure et enregistrements du profileur |
| `crates/sf-sim` | simulation de matériaux par chunks |
| `crates/sf-game` | règles du jeu |
| `crates/sf-net` | transport pair-à-pair et signalisation |
| `crates/sf-session` | lobby, construction, lockstep |
| `crates/sf-assets` | sprites, sons, polices |
| `crates/sf-app` | le jeu (raylib) |
| `crates/sf-signal` | serveur de signalisation compatible PeerJS |
| `crates/sf-mobile` | points d'entrée mobiles : bibliothèque de l'application Android, exécutable de l'application iOS |
| `mobile/android`, `mobile/ios` | projet Gradle, ressources iOS et scénarios de démarrage |
| `tools/xtask` | tâches de développement |
| `tools/sf-stress` | scénarios de charge de la simulation, sans fenêtre |
| `tools/sf-fuzz` | fuzzer par mutation des entrées non fiables (`cargo run -p sf-fuzz`) |

## Commandes

| Commande | Effet |
|---|---|
| `cargo run -p sf-app` | lance le jeu natif |
| `cargo run -p sf-app --release` | lance le jeu natif en mode optimisé |
| `cargo xtask web --release` | construit le wasm dans target/web-dist et refuse un jeu plus lourd de plus de 1 % que le budget de `docs/perf-budgets.json` |
| `cargo xtask site` | construit le wasm et le site, à tester avec `bun run preview` dans web/ |
| `cargo xtask web --watch` | sert la page de jeu (`http://localhost:5173/play`) et reconstruit le wasm à chaque modification de `crates/`, la page se recharge seule |
| `cargo xtask bench-dev [--write]` | rejoue les boucles de développement dans un espace de travail et affiche leurs durées (`--write` les reporte dans `docs/PERF.md`) |
| `cargo xtask profile record [--web] [--net <réseau>]` | joue une partie de bots, enregistre où passe le temps et affiche le rapport (`--net` : en ligne, avec un réseau simulé `local`, `bon`, `moyen` ou `mauvais`) |
| `cargo xtask profile view <fichier>` | ouvre un enregistrement du profileur dans une timeline (voir aussi `report`, `frame`, `diff`, `export`) |
| `cargo xtask net-stress [--profile <nom>] [--real] [--seconds <n>] [--repeat <n>] [--out <dossier>]` | joue la même partie en ligne sous huit conditions réseau et affiche délais et blocages (`--real` ajoute la vraie pile WebRTC à travers un relais et l'écart avec le modèle) |
| `cargo xtask ci` | lance les contrôles de l'intégration continue, en parallèle |
| `cargo xtask test` | lance les tests qu'une modification peut toucher, les autres sont déjà verts (`--no-cache` relance tout, `--quick` saute les tests de plus d'une seconde) |
| `cargo xtask resident status` | montre où en est le résident, le processus qui vérifie chaque enregistrement en arrière-plan (`stop` l'arrête ; il part avec la première commande `test` ou `ci`, sauf avec `SANDFIGHT_RESIDENT=non`, et s'arrête seul après 30 minutes sans activité) |
| `cargo xtask slot open <branche>` | ouvre la branche dans un espace de travail permanent, qui garde sa compilation d'une branche à l'autre, et affiche son chemin ; un espace neuf reçoit une copie liée du `target` le plus proche, et la première modification de chaque crate y est plus lente, une fois (voir aussi `list`, `close`, `refresh`) |
| `cargo bench -p sf-sim` | benchmarks de la simulation |

## Android et iOS

Les publications (tags `v*`) joignent `sandfight-android.apk` et `sandfight-ios-unsigned.ipa`. L'architecture et les limites connues sont décrites dans la section "Applications mobiles" de [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

### Android (8.0 ou plus)

Installer l'APK publié : le télécharger sur l'appareil, puis autoriser l'installation depuis le navigateur quand Android le demande.

Construire :

- prérequis : JDK 21, Gradle 8.14.3 (dans le `PATH`, ou chemin dans `GRADLE`), CMake, SDK Android `platforms;android-36`, `build-tools;36.0.0` et `ndk;29.0.14206865`, `ANDROID_HOME` défini (ou `ANDROID_NDK_HOME`) ;
- cibles Rust : `rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android` ;
- `cargo xtask mobile android --release` produit `target/dist/sandfight-android.apk` (sans `--release` : version de débogage) ;
- installer sur un appareil en débogage USB : `adb install -r target/dist/sandfight-android.apk`.

Signature : sans variables, l'APK (version de débogage comprise) est signé avec la clé publique versionnée dans le dépôt, `mobile/android/public.keystore` (alias `sandfight`, mot de passe `sandfight`). Chaque publication s'installe donc par-dessus la précédente, sans désinstaller. Cette clé est publique : n'importe qui peut signer un APK que le téléphone acceptera comme mise à jour, il faut donc ne télécharger que depuis les publications du dépôt. Passer plus tard à une clé privée demandera de désinstaller l'application une seule fois (les réglages sont perdus). Pour une clé à soi, définir `SANDFIGHT_KEYSTORE` (chemin du magasin, absolu ou relatif à la racine du dépôt), `SANDFIGHT_KEYSTORE_PASSWORD`, `SANDFIGHT_KEY_ALIAS` et `SANDFIGHT_KEY_PASSWORD` ; elle signe alors la version release. `bash mobile/android/create-key.sh`, lancé dans un Codespace ou sous Linux, crée cette clé, la sauvegarde dans un dépôt privé et remplit les secrets. Pour les publications, les secrets du dépôt sont `SANDFIGHT_KEYSTORE_BASE64` (le magasin encodé en base64), `SANDFIGHT_KEYSTORE_PASSWORD`, `SANDFIGHT_KEY_ALIAS` et `SANDFIGHT_KEY_PASSWORD`. Sans aucun de ces secrets, la publication est signée avec la clé publique du dépôt ; si une partie seulement est définie, la publication Android échoue en nommant ceux qui manquent.

### iOS et iPadOS (16.0 ou plus)

Le plus simple est de jouer dans le navigateur. Le paquet publié n'est pas signé : il ne s'installe qu'après signature avec son propre compte Apple.

Construire (macOS avec Xcode) :

- cibles Rust : `rustup target add aarch64-apple-ios aarch64-apple-ios-sim` ;
- `cargo xtask mobile ios --release` produit `target/dist/sandfight-ios-unsigned.ipa` ;
- `cargo xtask mobile ios --simulator` produit `target/ios/iphonesimulator/Sand Fight.app`, à installer avec `xcrun simctl install booted "target/ios/iphonesimulator/Sand Fight.app"` ;
- SDL3 est téléchargée depuis ses publications GitHub et vérifiée par SHA-256.

Signer et installer (procédures non essayées sur un appareil) :

- avec un outil de signature personnelle tel que AltStore ou Sideloadly, qui prend l'ipa et un identifiant Apple ;
- ou à la main : obtenir avec Xcode un certificat de développement et un profil d'approvisionnement pour un identifiant d'application à soi (le reporter dans `mobile/ios/Info.plist` puis reconstruire), décompresser l'ipa, copier le profil en `Payload/Sand Fight.app/embedded.mobileprovision`, signer avec `codesign` le cadre `SDL3.framework` puis l'application avec les droits du profil, recompresser `Payload` et installer avec `xcrun devicectl device install app` ;
- avec un compte Apple gratuit, la signature expire après 7 jours.

### Contrôles GitHub

Le workflow `mobile` a un travail par application (quand il passe : voir [Intégration continue](#intégration-continue)).

- `android` construit l'APK, lance les tests Gradle et un scénario sur émulateur.
- `ios` construit l'application, lance un scénario sur simulateur et construit l'ipa.
- Les captures et journaux sont en artefacts.

## Site web

Le site est publié sur GitHub Pages : `https://julesgrc0.github.io/sandfight/`. Il est reconstruit à chaque modification sur main et à chaque release (workflow `pages`).

- macOS et Linux : `curl -fsSL https://julesgrc0.github.io/sandfight/sh | sh`
- Windows : `irm https://julesgrc0.github.io/sandfight/ps.txt | iex`
- `cargo xtask site --release` construit le jeu web et le site dans `web/build` ; `BASE_PATH` et `PUBLIC_GITHUB_REPO` règlent le chemin de base et le dépôt des liens.
- Crédits des ressources open source : page `https://julesgrc0.github.io/sandfight/credits`, données dans `web/src/lib/credits.ts`.
- La section d'installation propose l'APK et le navigateur sur téléphone ; le site lit la dernière publication au moment de sa construction et n'affiche un lien mobile que si le fichier y figure.
- Réglage à faire par le propriétaire : Settings > Pages > Source = GitHub Actions.
- Sur téléphone, la page de jeu s'affiche toujours en paysage (verrouillage si le navigateur le permet, sinon scène tournée), ouvre le clavier dans les champs de texte et cache la manette à l'écran devant une manette ou un clavier (voir la section "Page de jeu (web)" de [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)).
- Contrôle de la page avec le vrai jeu : `cargo xtask site --release`, puis dans web/ `bun run preview`, `bun run test:e2e`, `bun run test:stage` et `bun run test:bluetooth` (faux `navigator.bluetooth`, page hors ligne) (la CI les lance ; navigateur : `bunx playwright install --with-deps chromium`).

## Environnement cloud

`tools/xtask/cloud.sh` prépare une session cloud déjà compilée : il installe emsdk (dans la version de la CI) et les paquets du site s'ils manquent, télécharge les crates, lance `cargo xtask ci` (tests compilés, clippy, contrôle du site, verdicts enregistrés) puis `cargo xtask web`. Le tout tient dans un budget de 240 s (`SANDFIGHT_CLOUD_BUDGET`) : une étape qui n'a plus de temps est sautée et annoncée, et le script ne fait jamais échouer la session.

Le disque laissé par le script d'installation de l'environnement est photographié puis repris par les sessions suivantes. Ligne à y mettre :

```sh
if [ -f sandfight/tools/xtask/cloud.sh ]; then bash sandfight/tools/xtask/cloud.sh; fi
```

## Intégration continue

Une pull request ne lance que l'essentiel, sous Linux. Les autres systèmes passent après la fusion ou à la demande.

| Workflow | Quand | Contenu |
|---|---|---|
| `ci` | chaque poussée sur main ou sur une pull request, sauf si tout ce qu'elle change est en Markdown ou dans `.claude/` | `cargo xtask ci` ; jeu web, budget de taille et page de jeu dans un navigateur |
| `desktop` | chaque poussée et pull request (Linux), main (les trois systèmes), chaque lundi, avant chaque publication, à la demande | tests sous Linux, Windows et macOS |
| `mobile` | main, à la demande | applications Android et iOS |
| `pages` | main, quand le jeu ou le site change | publication du site |
| `release` | tag `v*` | tests `desktop`, puis paquets et publication du site |

À la demande : poser l'étiquette `linux`, `windows`, `macos`, `android` ou `ios` sur une pull request lance un passage de ce système, un seul. Pour recommencer, retirer l'étiquette et la remettre. Sans pull request : Actions > `desktop` ou `mobile` > Run workflow.

Le travail Linux de `desktop` et le travail web reprennent la compilation du passage précédent : seuls les crates modifiés sont recompilés. Une pull request ne relance que les tests et les contrôles qu'elle peut toucher ; main relance tout. Le travail web est sauté sur une pull request dont le contenu utile au jeu web et au site est déjà passé au vert ; sur main il passe toujours.

Les minutes sont gratuites tant que le dépôt est public. S'il redevient privé, GitHub les compte et une minute de macOS en vaut dix de Linux : `desktop` (Windows et macOS) et `mobile` ne passent alors plus d'eux-mêmes sur main. Durées et coûts : [docs/PERF.md](docs/PERF.md).

## Rejoindre une partie

- Sans internet : En ligne passe par le Bluetooth (4 joueurs, sans code, la partie se choisit dans la liste "À proximité") ; les appareils sans Bluetooth compatible masquent alors le bouton. Un navigateur qui a Web Bluetooth (Chromium : Chrome, Edge ; ni Firefox ni Safari) peut seulement rejoindre, la partie se choisissant dans la fenêtre du navigateur ; l'hôte reste l'application.
- Code : l'hôte affiche un code de six caractères ; dans En ligne puis "Rejoindre", saisissez-le (minuscules et espaces acceptés).
- Lien : "Copier le lien" donne `sf://join/CODE` sur ordinateur et `#join=CODE` sur le web ; le coller dans "Rejoindre" fonctionne, et ouvrir le lien lance le jeu et rejoint directement. Un second lancement démarre une nouvelle instance qui rejoint.
- Application mobile : un lien reçu pendant une partie demande confirmation avant de la quitter, et un lien qui désigne un autre serveur de signalisation remplit seulement l'écran Rejoindre.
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
| Spectateur : vitesse x1 à x4 | touches 1 à 4, ou haut et bas (partie locale sans unité humaine vivante) |

Le tutoriel (Jouer, puis Tutoriel) apprend chaque arme par une mission et chaque élément par une leçon de bac à sable.
