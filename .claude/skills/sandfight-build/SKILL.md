---
name: sandfight-build
description: Construire, tester et vérifier Sand Fight en local (fmt, clippy, tests, CI locale).
---

# Construire et vérifier Sand Fight

Toutes les commandes se lancent depuis la racine du workspace.

- `cargo xtask ci` : vérification du formatage, clippy avec `-D warnings`, tests du workspace et contrôle du site, en parallèle.
- `cargo xtask test` : tests du workspace qu'une modification peut toucher (`--quick` saute les tests de plus d'une seconde, `--no-cache` relance tout).
- Le résident vérifie chaque enregistrement en arrière-plan : modifier le fichier, puis lancer la commande dans un second temps, elle lit le verdict déjà prêt.
- `cargo xtask slot open <branche>` : ouvre la branche dans un espace de travail permanent, qui garde sa compilation d'une branche à l'autre, et affiche son chemin.
- `cargo test -p <crate>` : tests d'une seule crate.
- `cargo run -p sf-app` : lance l'application native.

Un commit exige `cargo xtask ci` au vert.
