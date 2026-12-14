---
name: sandfight-perf
description: Mesurer et suivre les performances de Sand Fight (bancs criterion, compteurs F3, docs/PERF.md).
---

# Performances de Sand Fight

Toutes les commandes se lancent depuis la racine du workspace.

- `cargo bench -p sf-sim` lance les bancs criterion.
- Comparer les résultats avec le tableau de référence de docs/PERF.md.
- F3 dans l'application affiche les fps, les ms de simulation par tick et les chunks actifs.
- Consigner chaque nouvelle mesure dans docs/PERF.md sous forme de ligne datée avec la machine, le commit et les chiffres.
