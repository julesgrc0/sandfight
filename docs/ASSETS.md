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

## Sons

Les effets sonores sont synthétisés sans aucune lecture de fichier : chaque préréglage de `Sfx` décrit un `SynthParams` et `Sfx::wav()` renvoie les octets d'un WAV mono, 44 100 Hz, PCM 16 bits.

- Le rendu est déterministe : le bruit vient d'un xorshift local initialisé par `seed`, jamais du système.
- Chaque préréglage dure au plus 2,5 s.
- Les paramètres hors limites sont ramenés dans leur intervalle ; une valeur non finie prend la valeur de `SynthParams::default()`.
- Les 28 préréglages : `ui_click`, `ui_hover`, `ui_confirm`, `ui_back`, `paint`, `jump`, `land`, `step`, `hurt`, `death`, `shoot`, `rocket_launch`, `grenade_bounce`, `explosion_small`, `explosion_large`, `dig`, `splash`, `sizzle`, `teleport`, `mine_place`, `mine_beep`, `airstrike`, `crate_drop`, `pickup`, `turn_start`, `timer_tick`, `victory`, `defeat`.
