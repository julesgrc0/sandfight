# Sand Fight

Artillerie 2D au tour par tour sur un terrain de sable destructible, en pixel art, à 2 à 8 joueurs.
Armes, bâtiments, char, hélicoptère et foreuse ; en local, contre des bots ou en ligne en pair à pair.
Rust et raylib : navigateur, macOS, Windows, Linux, Android et iOS.

## Jouer

- Navigateur : [la page du jeu](https://julesgrc0.github.io/sandfight/play), sans rien installer.
- Téléchargements : [la page d'accueil](https://julesgrc0.github.io/sandfight/) propose la dernière publication, APK compris.
- macOS et Linux : `curl -fsSL https://julesgrc0.github.io/sandfight/sh | sh`
- Windows : `irm https://julesgrc0.github.io/sandfight/ps.txt | iex`
- Tutoriel (Jouer, puis Tutoriel) : des missions par arme et véhicule, jusqu'à trois étoiles, et une leçon par élément.

| Action | Touches |
| --- | --- |
| Marcher, viser | flèches ou A/D et W/S |
| Sauter, saut arrière | Entrée, Q ou Retour arrière |
| Tirer | Espace maintenu puis relâché ; Maj pour viser finement |
| Arme, mèche | Tab ou clic droit, touches 1 à 5 |
| Cibler, caméra, zoom | clic gauche, glisser au bouton droit, molette |
| Pause | Échap |

## Construire

Rust à la version de `rust-toolchain.toml`.

- `cargo run -p sf-app --release` : le jeu natif.
- Web : emsdk dans `~/emsdk` (ou `EMSDK`), `bun`, puis `cargo xtask site --release`.
- Contribuer : règles dans [CLAUDE.md](CLAUDE.md) ; `cargo fmt --all` puis `cargo xtask ci` avant un commit.
- Mécanismes : [ARCHITECTURE](docs/ARCHITECTURE.md), [PERF](docs/PERF.md), [ASSETS](docs/ASSETS.md).

## Commandes courantes

`cargo xtask help` affiche toutes les commandes et leurs options.

| Commande | Effet |
| --- | --- |
| `cargo xtask ci` | contrôles de l'intégration continue |
| `cargo xtask test [--quick]` | tests qu'une modification peut toucher |
| `cargo xtask web --watch` | page de jeu rechargée à chaque modification de `crates/` |
| `cargo xtask web --release` | wasm dans `target/web-dist`, avec contrôle du budget de taille |
| `cargo xtask shots [<nom>...]` | planches d'images du jeu web, sans fenêtre |
| `cargo xtask slot open <branche>` | espace de travail permanent pour une branche |

## Android et iOS

Les publications (tags `v*`) joignent `sandfight-android.apk` et `sandfight-ios-unsigned.ipa`.

- Android 8.0 ou plus : JDK 21, Gradle 8.14.3 (`GRADLE`), CMake, `android-36`, `build-tools;36.0.0`, `ndk;29.0.14206865`, `ANDROID_HOME`.
- `rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`, puis `cargo xtask mobile android --release`.
- iOS 16.0 ou plus, sur macOS avec Xcode : `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`.
- `cargo xtask mobile ios --release` (ipa non signé) ou `--simulator`.
- L'ipa se signe avec son compte Apple (AltStore, Sideloadly ou `codesign`), non essayé ; compte gratuit : 7 jours.

Signature Android :

- Sans variable, clé publique du dépôt (`mobile/android/public.keystore`, alias et mot de passe `sandfight`).
- Cette clé permet à n'importe qui de signer une mise à jour : ne télécharger que depuis les publications du dépôt.
- Clé à soi : `SANDFIGHT_KEYSTORE`, `SANDFIGHT_KEYSTORE_PASSWORD`, `SANDFIGHT_KEY_ALIAS`, `SANDFIGHT_KEY_PASSWORD`.
- Secrets de publication : les mêmes, avec `SANDFIGHT_KEYSTORE_BASE64` ; incomplets, la publication échoue.
- `bash mobile/android/create-key.sh` crée la clé ; en changer impose de désinstaller une fois.

## Rejoindre une partie

- Code à six caractères affiché par l'hôte, à saisir dans En ligne puis "Rejoindre".
- Lien : `sf://join/CODE` sur ordinateur, `#join=CODE` sur le web ; l'ouvrir rejoint directement.
- Sans internet : Bluetooth, 4 joueurs ; un navigateur avec Web Bluetooth peut seulement rejoindre.
- Autre serveur de signalisation : `SF_SIGNAL=hote:port` ou `?signal=hote:port`.

## Site et intégration continue

Le site GitHub Pages est reconstruit à chaque modification de main (Settings > Pages > Source = GitHub Actions).

- Une pull request lance Linux et le web ; une étiquette `linux`, `windows`, `macos`, `android` ou `ios` ajoute un passage.
- Retirer puis remettre l'étiquette relance ; sans pull request : Actions, `desktop` ou `mobile`, Run workflow.
- Sur main tous les systèmes passent tant que le dépôt est public ; privé, macOS compte dix fois Linux.
- `mobile` construit les deux applications, joue un scénario sur émulateur et simulateur, garde les captures.
- Session cloud : `if [ -f sandfight/tools/xtask/cloud.sh ]; then bash sandfight/tools/xtask/cloud.sh; fi` à l'installation.

## Crédits

Police, icônes et dépendances open source : page [credits](https://julesgrc0.github.io/sandfight/credits) (`web/src/lib/credits.ts`).
