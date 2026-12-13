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
## Sons

Les effets sonores sont synthétisés sans aucune lecture de fichier : chaque préréglage de `Sfx` décrit un `SynthParams` et `Sfx::wav()` renvoie les octets d'un WAV mono, 44 100 Hz, PCM 16 bits.

- Le rendu est déterministe : le bruit vient d'un xorshift local initialisé par `seed`, jamais du système.
- Chaque préréglage dure au plus 2,5 s.
- Les paramètres hors limites sont ramenés dans leur intervalle ; une valeur non finie prend la valeur de `SynthParams::default()`.
- Les 28 préréglages : `ui_click`, `ui_hover`, `ui_confirm`, `ui_back`, `paint`, `jump`, `land`, `step`, `hurt`, `death`, `shoot`, `rocket_launch`, `grenade_bounce`, `explosion_small`, `explosion_large`, `dig`, `splash`, `sizzle`, `teleport`, `mine_place`, `mine_beep`, `airstrike`, `crate_drop`, `pickup`, `turn_start`, `timer_tick`, `victory`, `defeat`.
