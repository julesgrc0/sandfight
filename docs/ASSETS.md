# Assets

Tous les assets sont du texte versionné dans `crates/sf-assets/data/`, compilé dans le binaire.

## Formats
Lignes vides entre les blocs, aucun commentaire.

| Fichier | Contenu |
| --- | --- |
| `data/sprites/*.sfs` | `sprite <nom> <largeur> <hauteur> <images>`, `timing` facultatif, lignes de pixels |
| `data/font.sfs`, `data/icons16.sfs` | police bitmap (latin, cyrillique) ; icônes Lucide générées |
| `data/sounds.sfx`, `data/chat.sft` | presets de synthèse ; messages rapides et répliques |
| `data/shaders/time.fs` | shader de la pilule temporelle |

- Pixels : `.` transparent, `1` `2` `3` couleurs d'équipe, sinon une clé de `palette.rs`.
- Un fichier de `data/` non inclus par `include_str!` ou `include_bytes!` fait échouer `static_data.rs`.

## Sprites
`Catalog::load` range chaque sprite sous son `SpriteId`, verrouillé par `EXPECTED` (`tests/suite/catalog.rs`).

1. Dessiner le bloc `sprite` dans le fichier de sa catégorie.
2. Ajouter la variante à `SpriteId`, `SpriteId::ALL`, `SpriteId::name` et la ligne à `EXPECTED`.
3. `cargo test -p sf-assets`, `cargo xtask sheets`, puis regarder `target/sheets/sprites.png`.

- `card_*`, `weapon_*`, `proj_*` et `held_*` sont en densité double : diviser taille et zoom par `density()`.
- `held_*` : trois images (repos, prête, tir), main principale immobile.
- Les apparences de saison sont calculées (`look.rs`) ; les soldats n'en reçoivent aucune.

## Charte des armes
La silhouette reconnaît l'arme ; `weapon_style.rs` contrôle couleurs, pixels isolés et contour.

- Contour `k` continu, lumière en haut à gauche, trois tons par matière, 10 couleurs au plus, aucun tramage.
- L'arme est le même objet sur la carte, au sol, en main et en projectile.

## Icônes, sons et crédits
Uniquement des icônes Lucide, avec leurs SVG et licence dans `crates/sf-assets/vendor/lucide/`.

- Nouvelle icône : copier le SVG de `lucide-static`, puis `cargo run -p sf-assets --example rasterize_icons`.
- Les sons sont déterministes et leur empreinte verrouillée (`sounds.rs`).
- Les crédits sont la page `/credits` (`web/src/lib/credits.ts`) ; un test exige toute dépendance directe.
