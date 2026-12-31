# Assets

Tous les assets sont du texte versionné dans `crates/sf-assets/data/`, compilé dans le binaire : rien n'est lu à l'exécution hors mode dev, réglages, lien profond et banc.

## Formats

Espaces de fin de ligne ignorés, lignes vides entre les blocs, aucun commentaire, erreurs avec numéro de ligne.

| Fichier | Contenu et format |
| --- | --- |
| `data/sprites/*.sfs` | `sprite <nom> <largeur> <hauteur> <images>`, `timing` facultatif, puis les lignes de pixels (64x64 et 16 images au plus) |
| `data/font.sfs` | police bitmap de hauteur 11 : ASCII, accents, lettres espagnoles et portugaises, alphabet russe ; repli `?` |
| `data/icons16.sfs` | icônes Lucide 16x16, fichier généré |
| `data/sounds.sfx` | un bloc `sound <nom>` par preset de synthèse |
| `data/shaders/time.fs` | shader de la pilule temporelle |
| `data/chat.sft` | `quick <id> <Emote> <texte>` et blocs `pool <nom>` de répliques (`w` poids, `c` délai) |

- Dans un sprite : `.` transparent, `1`, `2`, `3` couleur d'équipe claire, de base, sombre, sinon une clé de la palette.
- `include_str!` ou `include_bytes!` obligatoire : `static_data.rs` échoue sur un fichier non embarqué.

## Palette et catalogue

`palette.rs` fixe les couleurs partagées (une lettre par clé) et les 8 équipes (`Team::ALL`).

- Dessin : contour sombre d'un pixel, lumière en haut à gauche, 4 nuances au plus par teinte, sprites tournés vers la droite.
- `Catalog::load` range chaque sprite sous son `SpriteId` ; `EXPECTED` (`tests/suite/catalog.rs`) verrouille taille, images et équipe.
- `SpriteId::density()` vaut 2 pour `card_*`, `weapon_*`, `proj_*`, `held_*` : diviser taille et zoom par la densité.
- Un sprite double densité est redessiné, pas agrandi (`no_double_density_sprite_is_a_plain_upscale`).
- `held_*` : arme en main avec gants, trois images (repos, prête, tir), main principale immobile.

### Ajouter un sprite

1. Dessiner le bloc `sprite` dans le fichier de sa catégorie.
2. Ajouter la variante à `SpriteId`, `SpriteId::ALL` et `SpriteId::name` (`catalog.rs`).
3. Ajouter la ligne à `EXPECTED` et le total attendu.
4. `cargo test -p sf-assets`, puis `cargo xtask sheets` et regarder `sprites.png`.

## Charte des armes

L'arme se reconnaît d'abord à sa silhouette ; `weapon_style.rs` contrôle couleurs, pixels isolés et contour.

- Armes longues et basses, sur toute la largeur ; contour `k` continu, sauf flammes, faisceaux et étincelles.
- Trois tons par matière, un reflet sur métal et verre, 10 couleurs au plus, ni pixel isolé ni tramage, pentes régulières.
- Matières : métal `m n o`, bois `p q`, rouge `R T`, vert `G H`, verre `u v x`, feu `y z l`, corde `s d e`.
- Même objet sur la carte, au sol, en main et en projectile ; gants `B C D` fixes, recul d'un pixel au tir.

## Apparences et parachutes

`look.rs` calcule chaque saison ou fête depuis le sprite de base : recoloration, calque `look_*` de `looks.sfs`, puis neige.

- Les soldats n'ont aucun accessoire saisonnier ; leur apparence personnalisée vient de `skins.sfs` et `skin.rs`.
- `Canopy` : huit toiles, mêmes cordes, contour et transparence que `parachute`, seul l'intérieur change.

## Outils

Le menu Développement (debug natif) édite sprites, sons et chat (`crates/sf-app/src/dev/`) ; F1 liste les raccourcis.

- Un enregistrement écrit dans `data/` (`source_dir`) ; il devient permanent après commit et recompilation.
- `cargo xtask sheets` écrit dans `target/sheets` : palette, sprites, police, icônes, apparences, armes, saisons.
- Regarder la planche concernée après chaque sprite, glyphe ou icône modifié.

## Icônes, sons et crédits

Les icônes d'interface sont uniquement Lucide (ISC), SVG d'origine dans `crates/sf-assets/vendor/lucide/`.

- Nouvelle icône : copier le SVG et `LICENSE` depuis `lucide-static` (archive extraite sans rien exécuter), rien d'autre.
- Puis `cargo run -p sf-assets --example rasterize_icons`, `cargo test -p sf-assets`, et la version dans `web/src/lib/credits.ts`.
- Sons : `Sfx::wav` est déterministe (WAV mono 44,1 kHz) ; l'empreinte de chaque son est verrouillée (`sounds.rs`).
- Crédits : page `/credits` du site, source `credits.ts`, dont le test exige toute dépendance directe.
