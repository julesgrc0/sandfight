---
name: sandfight-build
description: Construire, tester et vérifier Sand Fight en local (fmt, clippy, tests, CI locale).
---

# Construire et vérifier Sand Fight

Toutes les commandes se lancent depuis la racine du workspace.

- `cargo xtask ci` : vérification du formatage, clippy avec `-D warnings`, tests du workspace et build de sf-app.
- `cargo test -p <crate>` : tests d'une seule crate.
- `cargo run -p sf-app` : lance l'application native.

Un commit exige `cargo xtask ci` au vert.
