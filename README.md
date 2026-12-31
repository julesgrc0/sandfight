# Sand Fight

Artillerie 2D au tour par tour sur un terrain de sable destructible, en pixel art, à 2 à 8 joueurs.
Armes, bâtiments, char, hélicoptère, foreuse et sous-marin ; en local, contre des bots ou en ligne en pair à pair.
Rust et raylib : navigateur, macOS, Windows, Linux, Android et iOS.

## Jouer

- Navigateur : [la page du jeu](https://julesgrc0.github.io/sandfight/play), sans rien installer.
- Téléchargements : [la page d'accueil](https://julesgrc0.github.io/sandfight/) propose la dernière publication, APK compris.
- macOS et Linux : `curl -fsSL https://julesgrc0.github.io/sandfight/sh | sh`
- Windows : `irm https://julesgrc0.github.io/sandfight/ps.txt | iex`
- Terrain "Forme de la carte" : chacun trace son horizon, le jeu construit la carte dessous.
- Tutoriel (Jouer, puis Tutoriel) : des missions par arme et véhicule, jusqu'à trois étoiles, et une leçon par élément.

| Action | Touches |
| --- | --- |
| Marcher, viser | flèches ou A/D et W/S |
| Sauter, saut arrière | Entrée, Q ou Retour arrière |
| Tirer | Espace maintenu puis relâché ; Maj pour viser finement |
| Arme, mèche | Tab ou clic droit, touches 1 à 5 |
| Cibler, caméra, zoom, pause | clic gauche, glisser au bouton droit, molette, Échap |

## Construire
Rust à la version de `rust-toolchain.toml` ; règles de contribution dans [CLAUDE.md](CLAUDE.md).

- `cargo run -p sf-app --release` : le jeu natif ; web : emsdk, `bun`, puis `cargo xtask site --release`.
- Mécanismes et mesures : [ARCHITECTURE](docs/ARCHITECTURE.md), [PERF](docs/PERF.md), [ASSETS](docs/ASSETS.md).

## Commandes courantes

`cargo xtask` sans argument affiche les commandes ; à lancer avant un commit : `cargo xtask ci`.

| Commande | Effet |
| --- | --- |
| `cargo xtask ci` | contrôles de l'intégration continue |
| `cargo xtask test [--quick]` | tests qu'une modification peut toucher |
| `cargo xtask web [--release \| --watch]` | wasm avec budget de taille, ou page rechargée à chaud |
| `cargo xtask shots [<nom>...]` | planches d'images du jeu web, sans fenêtre |

## Mobile
Les publications (tags `v*`) joignent `sandfight-android.apk` et `sandfight-ios-unsigned.ipa`.

- Android : JDK 21, Gradle 8.14.3, CMake, SDK et NDK 29, puis `cargo xtask mobile android --release`.
- iOS, sur macOS avec Xcode : `cargo xtask mobile ios --release` (ou `--simulator`).
- L'ipa n'est pas signé : le signer avec son compte Apple (non essayé sur appareil).

Signature Android :

- Par défaut, la clé publique du dépôt signe : ne télécharger que depuis les publications.
- Clé privée : variables ou secrets `SANDFIGHT_KEY*`, créés par `bash mobile/android/create-key.sh`.
- Changer de clé impose de désinstaller l'application une fois.

## Rejoindre une partie

- Code à six caractères affiché par l'hôte, à saisir dans En ligne puis "Rejoindre".
- Lien : `sf://join/CODE` sur ordinateur, `#join=CODE` sur le web ; l'ouvrir rejoint directement.
- Sans internet : Bluetooth, 4 joueurs ; autre serveur : `SF_SIGNAL=hote:port` ou `?signal=hote:port`.

## Contrôles GitHub
Une pull request lance Linux et le web ; main lance tous les systèmes et publie le site.

- Étiquette `linux`, `windows`, `macos`, `android` ou `ios` : un passage de ce système ; la reposer relance.
- Tant que le dépôt est public les minutes sont gratuites ; privé, macOS compte dix fois Linux.

## Crédits

Police, icônes et dépendances open source : page [credits](https://julesgrc0.github.io/sandfight/credits) (`web/src/lib/credits.ts`).
