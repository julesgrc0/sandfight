---
name: sandfight-visuel
description: Voir Sand Fight sans fenêtre (filmer une arme, un véhicule, un écran ou une leçon, lire la planche, recadrer, comparer avant et après).
---

# Voir le jeu sans fenêtre

`cargo xtask shots [<nom>...]` construit le site (hors release), joue la scène dans Chromium et écrit `target/captures/<nom>/planche.png` (images dans `images/`).

| Filmer | Noms |
| --- | --- |
| une arme, un véhicule | `rocket`, `tesla`, `tesla_water`, `machine_gun`, `tank`, `helicopter`, `borer`, `submarine` |
| un largage | `landing`, `supply`, `hauler` |
| un écran | `menus`, `reglages`, `saisons`, `partie`, `zooms`, `tour`, `temps`, `tactile`, `forme`, `formeTactile` |
| le tutoriel, un niveau | `tutoriel` (la page), `lecon` (mission Roquette Facile et leçon Terre) |
| les boutons au doigt | `appuis` (mission Grenade Difficile) |

- Sans nom, toutes les scènes de vitrine sont filmées ; un nom inconnu liste les noms valides.
- Un niveau : `niveau:<sujet>-<facile|moyen|difficile>` ou `niveau:lecon-<matière>` ; `--niveaux` les filme tous dans `<out>/niveaux/`.
- Lire la planche : 4 colonnes, numéro d'image en haut à gauche ; la confier à un agent `explorateur` avec des questions précises.

## Régler

| Option | Effet |
| --- | --- |
| `--from`, `--every`, `--count` | première image, écart (12), nombre (12) |
| `--crop 320x200`, `--at x,y`, `--scale 3` | recadrer et agrandir (640x400 centré sur l'action par défaut) |
| `--screen 390x844`, `--seed n` | taille d'écran, graine |
| `--out dossier`, `--no-build` | autre destination ; réutiliser le site déjà construit |
| `--after n` | niveaux : images attendues avant la photo |
| `--inset gauche,haut,droite,bas` | `appuis` : encoche et barres du téléphone, en pixels |

## Boutons au doigt

- Après tout changement du pavé ou du panneau de mission, filmer `appuis` : `cargo xtask shots appuis --screen 844x390`, puis `--screen 784x331 --inset 59,0,0,21`.
- Dans `<out>/appuis/`, une image par bouton (avant, pendant, 15 images après) et `rapport.json` (rectangle, pixels changés, effet attendu et mesuré, muet).

## Comparer avant et après

- Une arme ou un écran : `cargo xtask shots <nom> --out <avant>`, modifier, puis `--out <après>` avec les mêmes options.
- Pixel par pixel, dans `web/` : `bun run compare:images <site A> <site B> --out <dossier>` sur deux `web/build`.
