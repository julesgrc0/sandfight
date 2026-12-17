# Assets

## Formats de feuilles

Les fichiers de données sont du texte. Chaque ligne perd les espaces et le retour chariot de fin ; les lignes vides entre deux blocs sont ignorées. Une erreur indique toujours le numéro de ligne (à partir de 1) : en-tête invalide, couleur inconnue, largeur de ligne incorrecte, lignes manquantes ou nom en double.

### Sprites

```
sprite <nom> <largeur> <hauteur> <images>
```

Le nom suit `[a-z0-9_]+`, la largeur et la hauteur vont de 1 à 64, le nombre d'images de 1 à 16. L'en-tête est suivi de `hauteur * images` lignes, les images étant empilées de haut en bas, chacune de exactement `largeur` caractères :

- `.` : transparent ;
- `1`, `2`, `3` : couleur d'équipe claire, de base, sombre ;
- une clé de la palette.

### Police

```
font <hauteur> <ligne de base>
glyph <nom> <largeur>
```

La hauteur va de 1 à 32 et la ligne de base de 1 à la hauteur. Le nom d'un glyphe est un caractère ou le mot `space`, la largeur va de 1 à 16. Chaque glyphe est suivi de `hauteur` lignes de `largeur` cellules : `#` encre, `.` vide.

### Icônes

```
icons <taille>
icon <nom>
```

La taille va de 1 à 64 et le nom suit `[a-z0-9-]+`. Chaque icône est suivie de `taille` lignes de `taille` cellules, avec les mêmes caractères que la police.

## Palette

La palette partagée compte 32 couleurs. Chaque clé est une lettre ; `k` est le contour et `w` le reflet le plus clair.

| Clé | Usage | Couleur |
| --- | --- | --- |
| `k` | Contour | #16121c |
| `w` | Reflet | #fffaf0 |
| `s` | Sable clair | #f2d89a |
| `d` | Sable | #d9b46c |
| `e` | Sable moyen | #b38a4a |
| `f` | Sable sombre | #80602f |
| `c` | Argile claire | #d08a55 |
| `r` | Argile | #a95a3a |
| `t` | Argile sombre | #7a3a2a |
| `g` | Roche claire | #b4b0b0 |
| `h` | Roche | #82808a |
| `i` | Roche sombre | #56545f |
| `j` | Roche noire | #34323c |
| `m` | Métal clair | #a8b8c8 |
| `n` | Métal | #6d8096 |
| `o` | Métal sombre | #425468 |
| `p` | Bois clair | #9a6a3c |
| `q` | Bois sombre | #6a4326 |
| `u` | Eau claire | #7fd0e8 |
| `v` | Eau | #3a9ad0 |
| `x` | Eau profonde | #2062a8 |
| `y` | Feu jaune | #ffd23f |
| `z` | Feu orange | #ff8a1f |
| `l` | Lave | #e0381f |
| `b` | Acide | #b6f03c |
| `G` | Feuillage clair | #6cb04a |
| `H` | Feuillage sombre | #3c7a3a |
| `B` | Corps clair | #f6e6c8 |
| `C` | Corps | #e0c498 |
| `D` | Corps sombre | #bd9a70 |
| `N` | Interface | #2a3a66 |
| `O` | Interface sombre | #1a2444 |

## Équipes

Les chiffres `1`, `2` et `3` d'un sprite sont remplacés par la couleur claire, de base et sombre de l'équipe.

| Équipe | Claire | Base | Sombre |
| --- | --- | --- | --- |
| Rouge | #ff7a6a | #e0342e | #8a1a22 |
| Bleu | #7ab8ff | #2f6fe0 | #1a3a8a |
| Vert | #8ae070 | #3aa83a | #1e6a2a |
| Jaune | #fff07a | #f0c020 | #a87a10 |
| Violet | #c09aff | #8a52d8 | #4e2a8a |
| Cyan | #7af0f0 | #20b8c8 | #107a8a |
| Orange | #ffb060 | #f07820 | #a04210 |
| Rose | #ffa0d0 | #e85aa8 | #9a2a6a |

## Catalogue des sprites

`Catalog::load()` lit les six fichiers de `crates/sf-assets/data/sprites`, intégrés au binaire, et range chaque sprite sous son identifiant `SpriteId`. `Catalog::render(id, frame, team)` renvoie l'image RGBA de l'image `frame` du sprite aux couleurs de l'équipe `team` ; l'indice `frame` boucle sur le nombre d'images du sprite. Un fichier invalide ou un sprite absent arrête le chargement avec un message qui nomme le fichier ou le sprite ; les tests de `tests/catalog.rs` rendent ce cas impossible.

Règles de dessin :

- contour sombre de 1 px (`k`) autour des personnages et des objets ;
- lumière venant d'en haut à gauche, au plus 4 nuances par teinte ;
- chaque sprite regarde vers la droite, l'application le retourne au besoin ;
- couleurs de la palette uniquement, couleurs d'équipe seulement par `1`, `2` et `3` ;
- les unités sont des petites créatures originales : corps rond couleur sable, casque rond aux couleurs de l'équipe avec des lunettes, deux yeux sombres, petits pieds.

Les cadres `ui_panel`, `ui_button` et `ui_field` se découpent en 9 parties : coins de 3x3 px, bords de 3 px répétés, centre de 3x3 px répété.

| Fichier | Sprite | Taille | Images | Équipe | Contenu |
| --- | --- | --- | --- | --- | --- |
| `units.sfs` | `unit_idle` | 8x10 | 2 | oui | debout, respiration de 1 px |
| `units.sfs` | `unit_walk` | 8x10 | 4 | oui | cycle de marche |
| `units.sfs` | `unit_jump` | 8x10 | 1 | oui | impulsion du saut |
| `units.sfs` | `unit_fall` | 8x10 | 1 | oui | chute, bras levés |
| `units.sfs` | `unit_aim` | 8x10 | 1 | oui | visée, un oeil fermé ; l'application dessine l'arme à la main |
| `units.sfs` | `unit_hurt` | 8x10 | 1 | oui | écrasé, yeux fermés, étoile |
| `units.sfs` | `unit_victory` | 8x10 | 2 | oui | saut de joie, bras levés |
| `units.sfs` | `unit_grave` | 7x9 | 1 | oui | petite pierre tombale et fanion d'équipe |
| `weapons.sfs` | `weapon_rocket` | 9x4 | 1 | non | lance-roquettes |
| `weapons.sfs` | `weapon_rifle` | 9x3 | 1 | non | fusil |
| `weapons.sfs` | `weapon_grenade` | 4x4 | 1 | non | grenade |
| `weapons.sfs` | `weapon_fist` | 5x4 | 1 | non | gant de boxe |
| `weapons.sfs` | `weapon_dynamite` | 3x6 | 1 | non | bâton et mèche |
| `weapons.sfs` | `weapon_drill` | 7x4 | 1 | non | perceuse |
| `weapons.sfs` | `weapon_mine` | 6x3 | 1 | non | mine |
| `weapons.sfs` | `weapon_radio` | 4x6 | 1 | non | radio à antenne (frappe aérienne) |
| `weapons.sfs` | `weapon_sand_bomb` | 5x5 | 1 | non | sac de sable |
| `weapons.sfs` | `weapon_water_bomb` | 5x5 | 1 | non | ballon d'eau |
| `weapons.sfs` | `weapon_teleporter` | 5x5 | 1 | non | téléporteur |
| `weapons.sfs` | `weapon_lava_cocktail` | 4x6 | 1 | non | bouteille de lave |
| `weapons.sfs` | `weapon_acid_flask` | 4x6 | 1 | non | fiole d'acide |
| `weapons.sfs` | `weapon_rock_wall` | 6x5 | 1 | non | blocs de pierre |
| `cards.sfs` | `card_rocket`, `card_grenade`, `card_rifle`, `card_dynamite`, `card_drill`, `card_airstrike`, `card_sand_bomb`, `card_water_bomb`, `card_lava_cocktail`, `card_acid_flask`, `card_teleporter`, `card_mine`, `card_rock_wall`, `card_fist` | 12x12 | 1 | non | images d'inventaire, plus détaillées que l'arme tenue |
| `projectiles.sfs` | `proj_rocket` | 6x3 | 2 | non | roquette, flamme qui vacille |
| `projectiles.sfs` | `proj_missile` | 3x6 | 2 | non | missile de frappe aérienne, pointe en bas |
| `projectiles.sfs` | `proj_dynamite_lit` | 3x6 | 2 | non | mèche allumée qui crépite |
| `projectiles.sfs` | `proj_mine_armed` | 6x3 | 2 | non | voyant qui clignote |
| `props.sfs` | `crate_weapon` | 9x9 | 1 | non | caisse en bois |
| `props.sfs` | `crate_health` | 9x9 | 1 | non | caisse blanche à coeur rouge, sans croix |
| `props.sfs` | `parachute` | 11x7 | 1 | non | voile et suspentes |
| `props.sfs` | `crosshair` | 7x7 | 1 | oui | réticule de visée |
| `props.sfs` | `smoke` | 7x7 | 4 | non | bouffée qui grossit puis se dissipe |
| `props.sfs` | `spark` | 3x3 | 2 | non | étincelle |
| `ui.sfs` | `ui_panel` | 9x9 | 1 | non | panneau |
| `ui.sfs` | `ui_button` | 9x9 | 3 | non | bouton normal, survolé, enfoncé |
| `ui.sfs` | `ui_field` | 9x9 | 2 | non | champ de texte normal, actif |
| `ui.sfs` | `ui_knob` | 5x7 | 1 | non | curseur de glissière |

Le fond de l'accueil n'a pas de sprites propres : les sprites `town_*` (habitants, bombardier, bombe, citrouille, oeuf, chauve-souris, coeur, étoile, drapeau) sont retirés et le fond réutilise ceux du jeu (`unit_*` aux couleurs des équipes, `weapon_rock_wall`, `plane_jet`, `plane_cargo`, `proj_missile`, `crate_weapon`, `crate_health`, `parachute`, `emote_bubble`, `emote_icon`).

## Police bitmap

`Font::load()` lit `crates/sf-assets/data/font.sfs`, intégré au binaire. La police couvre exactement les caractères de `FONT_CHARS` : l'ASCII imprimable, de l'espace à `~`, et les lettres accentuées du français `éèêëàâäùûüîïôöç` et `ÉÈÊËÀÂÄÙÛÜÎÏÔÖÇ`.

L'en-tête `font 11 9` donne des glyphes de 11 lignes, la ligne de base passant sous la ligne 8 :

| Lignes | Contenu |
| --- | --- |
| 0 et 1 | accents des capitales |
| 2 à 8 | capitales et chiffres (la queue du `Q` peut descendre en 9), hampes de `b d f h k l t` |
| 2 et 3 | accents des minuscules, points de `i` et `j` |
| 4 à 8 | hauteur d'x des minuscules |
| 9 et 10 | jambages de `g j p q y` et cédilles |

- Chaque glyphe a sa largeur : 5 px pour la plupart des lettres et des chiffres, 1 à 3 px pour la ponctuation étroite, 3 px pour l'espace. `advance` vaut la largeur plus 1 et `line_height` vaut 12.
- Un caractère absent de `FONT_CHARS` prend le glyphe et l'avance de `?`. `\n` passe à la ligne sans rien dessiner, `\r` est ignoré.
- `measure(texte)` renvoie la largeur de la ligne la plus large (somme des avances moins 1, 0 pour une ligne vide) et la hauteur `lignes * 12 - 1`.
- `layout(texte)` renvoie un `GlyphPlacement` par caractère dessiné, espaces compris, au coin haut gauche du glyphe, lignes alignées à gauche.
- `render(texte, couleur)` renvoie une image de la taille donnée par `measure`, l'encre dans la couleur demandée, le reste transparent.

## Icônes d'interface

Les icônes d'interface sont uniquement des icônes Lucide (`lucide-static` 1.91.0, licence ISC, voir `CREDITS.md`). Les SVG d'origine et la licence sont dans `crates/sf-assets/vendor/lucide/`, leur version 16x16 dans `crates/sf-assets/data/icons16.sfs`, un fichier généré.

`IconSet::load()` lit ce fichier, intégré au binaire, et range chaque masque sous son `Icon`. `size()` vaut 16, `mask(icon)` renvoie le masque et `render(icon, couleur)` l'image RGBA, l'encre dans la couleur demandée, le reste transparent.

`Icon::lucide_name` donne le nom du fichier Lucide. Il reprend le nom de la variante en kebab-case, sauf pour `Close` (`x`), `Volume` (`volume-2`), `VolumeOff` (`volume-x`), `Undo` (`undo-2`), `Refresh` (`refresh-cw`), `Alert` (`triangle-alert`), `Home` (`house`), `Gamepad` (`gamepad-2`) et `Trash` (`trash-2`).

`cargo run -p sf-assets --example rasterize_icons` produit `data/icons16.sfs` :

- chaque SVG de `vendor/lucide`, dans l'ordre des noms de fichiers, passe de `stroke-width="2"` à `stroke-width="1.5"`, soit des traits de 1 px à l'échelle 16/24 ;
- resvg le rend dans une image de 16x16 px, à l'échelle 16/24, décalé d'un demi-pixel vers la droite et vers le bas ;
- un pixel d'alpha supérieur ou égal à 96 devient de l'encre ;
- la sortie est identique octet pour octet d'une exécution à l'autre.

Le décalage et le seuil viennent de l'échelle 2/3. Sans décalage, un trait posé sur une coordonnée Lucide multiple de 3 tombe entre deux pixels couverts chacun à 50 % : il disparaît ou double selon l'arrondi. Avec le décalage, un trait droit couvre un pixel entier, ou un pixel aux deux tiers et son voisin au tiers. Le seuil de 96 (37,5 %) garde le pixel aux deux tiers et les pixels des courbes et des diagonales, et rejette le voisin au tiers ; un seuil de 128 coupait les courbes de nombreuses icônes (engrenage, haut-parleur, manette, carte, coeur). Aucun réglage par icône n'est utilisé.

## Sons

Les effets sonores sont synthétisés : chaque préréglage de `Sfx` décrit un `SynthParams`, lu dans `crates/sf-assets/data/sounds.sfx` (inclus par `include_str!`, aucune lecture de fichier à l'exécution), et `Sfx::wav()` renvoie les octets d'un WAV mono, 44 100 Hz, PCM 16 bits.

- Le rendu est déterministe : le bruit vient d'un xorshift local initialisé par `seed`, jamais du système.
- Chaque préréglage dure au plus 2,5 s.
- Les paramètres hors limites sont ramenés dans leur intervalle ; une valeur non finie prend la valeur de `SynthParams::default()`.
- Les 30 préréglages : `ui_click`, `ui_hover`, `ui_confirm`, `ui_back`, `paint`, `jump`, `land`, `step`, `hurt`, `death`, `shoot`, `rocket_launch`, `grenade_bounce`, `explosion_small`, `explosion_large`, `dig`, `splash`, `sizzle`, `teleport`, `mine_place`, `mine_beep`, `airstrike`, `crate_drop`, `pickup`, `turn_start`, `timer_tick`, `victory`, `defeat`, `plane_drone`, `jet_pass`.

## Ajouter un sprite

1. Dessiner le sprite dans le fichier de `crates/sf-assets/data/sprites/` de sa catégorie, avec un bloc `sprite <nom> <largeur> <hauteur> <images>` qui suit les règles de dessin du catalogue.
2. Ajouter la variante à `SpriteId`, à `SpriteId::ALL` et à `SpriteId::name` dans `crates/sf-assets/src/catalog.rs`, en augmentant la taille de `ALL`.
3. Ajouter la ligne du sprite au tableau `EXPECTED` de `crates/sf-assets/tests/catalog.rs`, mettre à jour le nombre total de sprites vérifié par ce test, et compléter le tableau du catalogue ci-dessus.
4. Lancer `cargo test -p sf-assets`, régénérer les planches et regarder `sprites.png`.

## Apparences saisonnières

Les sprites ne sont pas dupliqués par saison : `crates/sf-assets/src/look.rs` calcule le sprite d'une apparence (`Look` : quatre saisons et six fêtes) à partir du sprite de base, dans cet ordre :

1. recoloration : chaque paire `de>vers` de clés de palette remplace la couleur de la clé `de` par celle de la clé `vers` (CrateWeapon, PlaneCargo, PlaneJet, Parachute) ;
2. calque : `crates/sf-assets/data/sprites/looks.sfs` (chargé directement, hors `SPRITE_FILES`) contient des sprites `look_<apparence>_<sprite>` de mêmes dimensions et même nombre d'images que le sprite visé ; `.` garde le pixel de base ;
3. chapeau de neige (Hiver, Noël, Nouvel An ; caisses, parachute, avions) : dans chaque colonne, le premier pixel opaque devient `w`, le suivant devient `m` s'il n'est pas `k` et si la colonne est paire ;
4. écharpe (Hiver, Noël, Nouvel An ; sprites Unit* sauf la tombe) : à la ligne `head_top + 4`, colonnes 1 à 6, chaque pixel opaque qui n'est pas `k` prend la première couleur en colonne paire et la seconde en colonne impaire. `head_top` est la première ligne dont les colonnes 2 à 5 sont toutes `k`.

`changed_sprites(look)` liste les sprites touchés ; `BattleView::set_look` ne re-rend que ceux-là.

## Planches de contrôle

`cargo run -p sf-assets --example contact_sheet -- target/sheets` écrit dans `target/sheets` :

- `palette.png` : les 32 couleurs de la palette, puis les trois teintes de chaque équipe ;
- `sprites.png` : chaque image de chaque sprite à l'échelle 4, les sprites d'équipe une fois par équipe ;
- `font.png` : chaque glyphe à l'échelle 3 sur un fond qui montre sa largeur et la zone sous la ligne de base, puis les phrases d'exemple ;
- `icons.png` : chaque icône à l'échelle 4 avec son nom Lucide écrit avec la police du jeu ;
- `looks.png` : une ligne par apparence (quatre saisons puis six fêtes, dans l'ordre de `Look::ALL`) avec la caisse d'arme, la caisse de soin, le parachute, l'avion cargo, le jet et le soldat au repos de l'équipe rouge, à l'échelle 6.

`cargo run -p sf-app --example season_swatches -- target/sheets` écrit `seasons.png` : une ligne par saison puis par fête, avec pour l'herbe, le feuillage, le bois, l'eau, le sable et la terre les quatre nuances puis les deux accents de la palette de rendu. `cargo xtask sheets` lance les deux exemples.

Regarder la planche concernée après chaque modification d'un sprite, d'un glyphe ou d'une icône.

## Régénérer les icônes

1. Lire la dernière version de `lucide-static` sur `https://registry.npmjs.org/lucide-static`, télécharger l'archive dans un dossier temporaire neuf et l'extraire avec `tar`, sans rien exécuter du paquet.
2. Copier dans `crates/sf-assets/vendor/lucide/` le fichier `icons/<nom>.svg` de chaque nom renvoyé par `Icon::lucide_name` et le fichier `LICENSE`, rien d'autre. Si Lucide a renommé une icône, mettre à jour `Icon::lucide_name` et la liste `LUCIDE_NAMES` de `tests/icons.rs`.
3. Lancer `cargo run -p sf-assets --example rasterize_icons`, puis `cargo test -p sf-assets`, et regarder `icons.png`.
4. Mettre à jour la version dans `CREDITS.md` et dans ce document.

## Éditeur de sprites et d'animations

Accès : menu Développement de l'accueil, présent dans les versions debug ou avec l'argument `--dev` (natif uniquement, absent du web).

Commandes : clic gauche maintenu pour peindre, clic droit pour la pipette, molette sur la toile pour le zoom, B pinceau, E gomme, Ctrl+Z annuler, Ctrl+S enregistrer, Gauche et Droite image précédente ou suivante, Espace lecture ou pause. Un coup de pinceau est une étape d'annulation (64 étapes au plus). Les sprites ont de 1 à 16 images ; la taille d'un sprite ne se change pas dans l'éditeur.

Enregistrement : chaque fichier modifié est réécrit dans `crates/sf-assets/data/sprites/` (chemin de `CARGO_MANIFEST_DIR` compilé dans le binaire). Après l'enregistrement, les parties lancées ensuite, le fond d'accueil et la scène de l'accueil utilisent les nouveaux sprites. Les calques de saison (`looks.sfs`) et les pièces d'apparence (`skins.sfs`) sont lus par `include_str!` : leurs modifications ne s'appliquent au jeu qu'après recompilation, l'aperçu de l'éditeur les montre tout de suite pour les calques.

Format normalisé : `write_sprites` écrit la ligne `sprite <nom> <largeur> <hauteur> <images>`, les lignes de chaque image, une ligne vide entre deux sprites et un saut de ligne final. Un test vérifie que chaque fichier de `data/sprites` se réécrit à l'identique et figure dans `sprite_files()` : un nouveau fichier `.sfs` doit y être enregistré.

### Format de sounds.sfx

Un bloc par son, dans l'ordre de `Sfx::ALL`, séparés par une ligne vide :

```
sound ui_click
freq_hz 1200
sustain_s 0.01
decay_s 0.04
volume 0.35
```

- Le nom est `Sfx::name()` (snake_case). Seuls les champs différents de `SynthParams::default()` sont écrits, dans l'ordre de déclaration de `SynthParams` ; un champ absent prend la valeur par défaut.
- `wave` vaut `square`, `saw`, `triangle`, `sine` ou `noise` ; `seed` est un entier ; les autres champs sont des flottants écrits avec la représentation la plus courte qui se relit à l'identique.
- `parse_sounds` refuse un son inconnu, un champ inconnu, une valeur invalide, un son en double et un son manquant ; `write_sounds` écrit le format normalisé. Un test garde l'empreinte du WAV de chaque son.
- `duration_s`, `envelope_track` et `frequency_track` (sf-assets) calculent la durée, l'amplitude et la fréquence avec les formules du synthétiseur ; l'éditeur s'en sert pour ses courbes.

## Éditeur de sons

Accès : bouton Sons du menu Développement (mêmes conditions que l'éditeur de sprites).

- Gauche : les 30 sons ; un son modifié est suivi de ` *`. Centre : enveloppe, fréquence (échelle logarithmique de 20 à 8000 Hz) et forme d'onde sur un axe du temps commun (au moins 0,05 s).
- Poignées à glisser : fin de l'attaque, fin du maintien (durée et impact), fin de l'extinction ; départ, pente au quart de la durée et fréquence minimale. Les positions sont cumulées : déplacer une poignée ne change que sa durée. L'axe est figé pendant un glissement.
- Droite : forme d'onde, un curseur par paramètre avec boutons moins et plus (pas d'un centième de la plage), graine, Lecture auto (joue le son à la fin de chaque glisser ou clic), Jouer (Espace), Rétablir (valeurs enregistrées du son), Enregistrer.
- Raccourcis : Ctrl ou Cmd (macOS) + S enregistre, + Z rétablit ; ils valent aussi pour l'éditeur de sprites.
- Enregistrer réécrit `crates/sf-assets/data/sounds.sfx` en entier et remplace aussitôt les sons modifiés de la banque audio ; les préréglages de `Sfx::params()` ne changent qu'après recompilation.
