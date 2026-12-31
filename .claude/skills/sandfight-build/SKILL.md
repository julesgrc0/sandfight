---
name: sandfight-build
description: Construire, tester, fuzzer et vérifier Sand Fight en local (fmt, clippy, tests, CI locale, fuzzing).
---

# Construire et vérifier Sand Fight

Toutes les commandes se lancent depuis la racine du workspace. Les règles générales (avant un commit, étiquettes de CI) sont dans CLAUDE.md.

- `cargo xtask ci` : formatage, clippy avec `-D warnings`, tests du workspace et contrôle du site, en parallèle. Un commit l'exige au vert, après `cargo fmt --all`.
- `cargo xtask test` : tests qu'une modification peut toucher ; `--quick` saute ceux de plus d'une seconde, `--no-cache` relance tout.
- Résident : après `test` ou `ci`, un processus vérifie chaque enregistrement ; `cargo xtask resident status | stop`, `SANDFIGHT_RESIDENT=non` s'en passe.
- Cache des essais : un succès est gardé dans `target/xtask/proven.bin`, commun aux espaces de travail ; un échec jamais.
- `cargo xtask slot open <branche> [base]` ouvre un espace de travail permanent, qui garde son `target` (un neuf reçoit une copie liée), et affiche son chemin ; `slot close <branche>`, `slot list` et `slot refresh` le gèrent.
- Un nouveau test d'intégration est un module de `tests/suite/` de sa crate (`crates/sf-app/src/suite/` pour `sf-app`), jamais un fichier à côté.
- `cargo test -p <crate>` : tests d'une seule crate.
- `cargo run -p sf-app` : lance l'application native (ouvre une fenêtre : jamais depuis un agent).

Pour mesurer, voir la compétence `sandfight-perf` ; pour la version web, `sandfight-web`.

Session cloud : mettre `if [ -f sandfight/tools/xtask/cloud.sh ]; then bash sandfight/tools/xtask/cloud.sh; fi` à l'installation de l'environnement.

## Fuzzing

`cargo run --profile fuzz -p sf-fuzz -- [--target <nom>] [--seconds <n>] [--seed <n>] [--replay <fichier>]` mute des entrées valides et vérifie que chaque décodeur de données non fiables rend une erreur au lieu de paniquer, de boucler ou d'allouer sans borne.

- Cibles (`tools/sf-fuzz/src/targets/`) : `fil`, `webrtc`, `proximite`, `signal-client`, `signal-serveur`, `message`, `hote`, `invite`, `sauvegarde`, `carte`, `delta`, `liens`. Sans `--target`, toutes passent, et `--seconds` (10 par défaut) est partagé entre elles ; `--seed` vaut 1 par défaut.
- Le profil `fuzz` (`Cargo.toml`) hérite de `release` avec `panic = "unwind"`, les contrôles de dépassement d'entiers et les assertions de débogage : sans lui, le profil `release` abandonne au lieu de laisser le fuzzer attraper la panique et ne détecte pas les dépassements.
- Un échec écrit l'entrée fautive dans `target/fuzz/<cible>/<empreinte>.bin` et fait échouer la commande.
- Rejouer : `cargo run --profile fuzz -p sf-fuzz -- --replay target/fuzz/<cible>/<empreinte>.bin` (la cible se lit dans le nom du dossier, sinon ajouter `--target`). Corriger le décodeur, rejouer jusqu'à "l'entrée passe", puis ajouter un test de régression dans la `tests/suite/` de la crate concernée.
- Ajouter une cible quand le code lit de nouveaux octets venus d'ailleurs (message réseau, signalisation, sauvegarde, enregistrement, lien) : un fichier dans `targets/`, déclaré dans `targets/mod.rs` (`mod` et `all()`), avec un corpus d'entrées valides.
