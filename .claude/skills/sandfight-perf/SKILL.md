---
name: sandfight-perf
description: Mesurer et suivre les performances de Sand Fight (bancs criterion, compteurs F3, docs/PERF.md).
---

# Performances de Sand Fight

Toutes les commandes se lancent depuis la racine du workspace.

- `cargo bench -p sf-sim` lance les bancs criterion.
- Comparer les résultats avec le tableau de référence de docs/PERF.md.
- F3 dans l'application affiche les fps, les ms de simulation par tick et les chunks actifs.
- Chaque nouvelle mesure remplace la ligne correspondante du tableau de référence de docs/PERF.md et met à jour le commit indiqué ; ne pas ajouter de ligne datée.
