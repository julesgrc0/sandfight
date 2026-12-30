# Assets

Tous les assets sont du texte versionné dans `crates/sf-assets/data/`, compilé dans le binaire (natif et wasm) : aucun fichier n'est lu à l'exécution hors des éditeurs du mode dev, des réglages, du lien profond et du banc de mesure. Sources : CC0, OFL, ISC ou créées pour le projet ; les crédits sont affichés par la page `/credits` du site (`web/src/lib/credits.ts`, un test exige d'y lister toute dépendance directe ajoutée).

## Formats

Pour tous les formats : les espaces et le retour chariot de fin de ligne sont ignorés, les lignes vides séparent les blocs, aucun commentaire. Une erreur donne toujours le numéro de ligne (à partir de 1).

| Fichier | Format | Contenu |
|---|---|---|
| `data/sprites/*.sfs` (14 fichiers : units, weapons, held, cards, projectiles, props, ui, emotes, planes, looks, skins, sky, décor, vehicles) | `sprite <nom> <largeur> <hauteur> <images>` puis, facultative, `timing <durée> ...`, puis `hauteur x images` lignes de `largeur` caractères | sprites ; `timing` donne une durée par image, de 1 à 120 images de jeu (sans elle, la cadence habituelle du sprite) ; nom `[a-z0-9_]+`, largeur et hauteur de 1 à 64, 1 à 16 images empilées de haut en bas |
| `data/font.sfs` | `font <hauteur> <ligne de base>` puis `glyph <nom> <largeur>` et `hauteur` lignes de `#` (encre) et `.` | police bitmap, hauteur 11, ASCII imprimable, accents français, lettres espagnoles et portugaises, alphabet russe ; `?` sert de glyphe de repli |
| `data/icons16.sfs` | `icons <taille>` puis `icon <nom>` et `taille` lignes de `#` et `.` | 90 icônes Lucide 16x16, fichier généré |
| `data/sounds.sfx` | blocs `sound <nom>` puis une ligne par paramètre (`wave`, `freq_hz`, `sustain_s`, `decay_s`, `volume`...) | 49 presets de synthèse de type sfxr |
| `data/shaders/time.fs` | GLSL, embarqué par `TIME_SHADER` (`lib.rs`) | shader de la pilule temporelle |
| `data/chat.sft` | `quick <id> <Emote> <texte>` (8, 16 au plus), puis blocs `pool <nom>` de lignes `line [w=N] [c=N] <texte>` | messages rapides et répliques par situation |

Dans un sprite : `.` transparent, `1`, `2`, `3` couleur d'équipe claire, de base et sombre, sinon une clé de la palette. Le pool de `chat.sft` doit exister, non vide, pour les 11 situations (hurt, relief, miss, mock, hit, friendly, mourn, panic, drown, hot, cold) ; `w` est le poids et `c` le délai de répétition.

## Palette et équipes

`crates/sf-assets/src/palette.rs` fixe 32 couleurs partagées, une lettre par clé : `k` contour, `w` reflet, sable (`s d e f`), argile (`c r t`), roche (`g h i j`), métal (`m n o`), bois (`p q`), eau (`u v x`), feu (`y z`), lave `l`, acide `b`, feuillage (`G H`), corps (`B C D`), interface (`N O`). Règles de dessin : contour sombre d'1 px autour des personnages et objets, lumière en haut à gauche, au plus 4 nuances par teinte, sprites tournés vers la droite (l'application les retourne), couleurs d'équipe seulement par `1`, `2`, `3`. Les 8 équipes (Rouge, Bleu, Vert, Jaune, Violet, Cyan, Orange, Rose) sont dans `Team::ALL`.

## Catalogue

`Catalog::load()` parse les 14 fichiers de `SPRITE_FILES` (`catalog.rs`) et range chaque sprite sous son `SpriteId` (193 identifiants dans `SpriteId::ALL` ; `held.sfs` porte les armes tenues en main ; `vehicles.sfs` porte les engins, le gros avion, leurs projectiles et le grand parachute ; `looks.sfs` et `skins.sfs` portent aussi des calques lus par `look.rs` et `skin.rs`, et `skins.sfs` les toiles `canopy_*`). `Catalog::render(id, image, equipe)` renvoie l'image RGBA. Un fichier invalide ou un sprite absent arrête le chargement avec un message qui nomme le fichier ou le sprite. Le test `tests/suite/catalog.rs` (tableau `EXPECTED`) verrouille nom, taille, nombre d'images et usage d'équipe de chaque identifiant, l'unicité des noms et la présence d'encre dans chaque image. Les cadres `ui_panel`, `ui_button`, `ui_field` se découpent en 9 parties (coins de 3x3).

## Densité double

`SpriteId::density()` vaut 2 pour les sprites `card_*`, `weapon_*`, `proj_*` et `held_*`, 1 pour les autres : deux pixels de dessin par case, donc la même taille à l'écran avec deux fois plus de détails. Tout ce qui dessine ou place l'un de ces sprites en cases divise sa taille et son zoom par la densité (`BattleView::sprite_size`, `SpriteSizes`, l'accueil) ; les cartes sont étirées à leur rectangle. Ces sprites ont des dimensions paires, sont vraiment redessinés (test `no_double_density_sprite_is_a_plain_upscale` : au moins 15 pour cent des pixels diffèrent de la moitié agrandie) et ne sont pas des doublements.

Un sprite `held_*` montre l'arme telle qu'on la tient, gants compris (`B`, `C`), tournée vers la droite, 28x16 au plus, en trois images : repos, prête à tirer, tir. La main principale reste dans la même case sur les trois images.

## Intégration statique

Chaque fichier de `data/` est inclus par `include_str!` ou `include_bytes!` (`SPRITE_FILES`, `look.rs`, `font.rs`, `icons.rs`, `audio/`, `chat.rs`). Le test `crates/sf-assets/tests/suite/static_data.rs` (`every_data_file_is_compiled_in`) parcourt `data/` et échoue si un fichier n'est référencé par aucun `include_*!` de `src/` : ajouter un fichier sans l'embarquer casse la CI. Les parseurs paniquent avec un message clair au premier chargement si un fichier embarqué est invalide, et les tests de chaque format le chargent.

## Mode dev : éditeurs et rechargement

Le menu Développement (build debug natif uniquement) propose l'éditeur de sprites et d'animations (pinceau, gomme, remplissage, ligne, rectangle, ellipse, sélection avec copier, couper, coller et retourner, pipette, symétrie, zoom, annuler et rétablir, enregistrer, lecture des images), l'éditeur de sons (paramètres de chaque preset avec écoute) et l'éditeur de chat et réactions (`crates/sf-app/src/dev/`). Ils écrivent dans `data/` via `source_dir()` seulement si ce dossier existe ; le catalogue courant passe par une seule `SpriteSource` qui retient les fichiers enregistrés, la table de chat est rechargée à l'enregistrement (`chat_table::reload`) et l'écoute des sons rend le preset édité sans recompiler. Les modifications ne deviennent permanentes qu'après commit des fichiers de `data/` et recompilation.

### Éditeur de sprites

- Outils : pinceau (B), gomme (E), remplissage (G), ligne (L), rectangle (R), ellipse (O), sélection (S), pipette (I). F1 affiche tous les raccourcis.
- Ligne de temps : la largeur d'une case suit la durée de l'image ; le bord droit ou les boutons - et + la changent. Elle écrit la ligne `timing`, effacée quand toutes les durées valent la cadence habituelle. L'accueil, le combat et l'aperçu la suivent.
- Pelure d'oignon (N) : 1 à 3 images avant (rouge) et après (bleu), opacité de 10 à 80 %, en boucle ou non. Elle reste sous l'image courante et n'est jamais enregistrée.
- Référence : garde l'image courante en fond, même en changeant de sprite, avec sa propre opacité.
- Différence : entoure les pixels changés depuis l'image précédente.
- Fond : damier, ciel, terre, noir ou blanc, pour le plan et l'aperçu.
- Aperçu : agrandi, avec à côté (ou dessous pour un sprite large) la taille du jeu à un zoom de combat habituel, densité 2 comprise. Les pièces du tank et de l'hélicoptère sont montrées assemblées.

## Planches de contrôle

`cargo xtask sheets` lance `cargo run -p sf-assets --example contact_sheet -- target/sheets` et `cargo run -p sf-app --example season_swatches -- target/sheets` :

- `palette.png` : les 32 couleurs puis les trois teintes de chaque équipe ;
- `sprites.png` : chaque image de chaque sprite à l'échelle 4, les sprites d'équipe une fois par équipe ;
- `font.png` : chaque glyphe à l'échelle 3 avec sa largeur, puis des phrases d'exemple ;
- `icons.png` : chaque icône à l'échelle 4 avec son nom Lucide ;
- `looks.png` : une ligne par apparence (quatre saisons, six fêtes) ;
- `weapons.png` : une ligne par arme (carte, objet lancé ou posé, trois images en main) puis les projectiles, à l'échelle 6 ;
- `seasons.png` : par saison et fête, les nuances et accents de la palette de rendu du terrain. La planche des apparences (`contact_sheet`) montre aussi l'herbe de chaque look ; l'herbe d'été est vert vif, celle du printemps et de la Saint-Valentin est tendre.

Regarder la planche concernée après chaque modification d'un sprite, d'un glyphe ou d'une icône.

## Ajouter un sprite

1. Dessiner le bloc `sprite` dans le fichier de sa catégorie sous `data/sprites/`.
2. Ajouter la variante à `SpriteId`, à `SpriteId::ALL` (et sa taille) et à `SpriteId::name` dans `catalog.rs`.
3. Ajouter la ligne au tableau `EXPECTED` et le total attendu dans `crates/sf-assets/tests/suite/catalog.rs`.
4. Lancer `cargo test -p sf-assets`, puis `cargo xtask sheets` et regarder `sprites.png`.

## Charte de dessin des armes

1. Silhouette d'abord : l'arme se reconnaît en aplat noir, le trait qui l'identifie (chargeur, lunette, ogive, crochet) est exagéré.
2. Armes longues, basses et pleines ; la longueur utilise toute la largeur du sprite.
3. Contour `k` d'un pixel, continu, sans coin doublé ; flammes, halos, faisceaux et étincelles sans contour.
4. Lumière en haut à gauche, trois tons par matière, un reflet `w` ou `m` de 2 à 4 pixels d'un seul tenant sur le métal et le verre.
5. Matières : métal `m n o`, bois `p q` (clair `c d`), rouge `R T`, vert peint `G H`, verre et énergie `u v x`, feu `y z l`, corde et toile `s d e`.
6. Au plus 10 couleurs par sprite, contour compris.
7. Pas de pixel isolé, d'ombre en coussin, de bande d'un pixel le long du contour ni de tramage ; pentes régulières (1,1,1 ou 2,2,2).
8. Une arme est le même objet sur la carte, l'objet, la main et le projectile ; la carte la montre en diagonale ou de trois quarts, plus détaillée.
9. Les cases des gants (`B C D`) restent à leur place sur les trois images : repos, prête, tir (recul d'un pixel, éclat à la bouche).
10. Le test `tests/suite/weapon_style.rs` contrôle les couleurs, les pixels isolés et le contour de tous les sprites d'armes.

## Apparences saisonnières

Les sprites ne sont pas dupliqués par saison : `look.rs` calcule le sprite d'un `Look` (quatre saisons et six fêtes) à partir du sprite de base, dans cet ordre : recoloration par paires de clés de palette (caisses, parachute, avions) ; calque `look_<apparence>_<sprite>` de `looks.sfs` (même taille, `.` garde le pixel de base) ; chapeau de neige en hiver, à Noël et au Nouvel An (premier pixel opaque de chaque colonne en `w`, le suivant en `m` si la colonne est paire et qu'il n'est pas `k`). Les soldats ne reçoivent aucun accessoire saisonnier (test `seasonal_looks_leave_the_unit_body_untouched`) ; leur apparence personnalisée (couleur, couvre-chef, visière, tenue, parachute) vient de `skins.sfs` et `skin.rs`. `changed_sprites(look)` liste les sprites touchés ; `BattleView::set_look` ne re-rend que ceux-là. Le ciel (4 bandes par look), l'eau (`water_colors`) et la palette du terrain (`RenderPalette` de sf-sim) suivent le même look. Détails : `docs/ARCHITECTURE.md`, section Thèmes du jour.

## Toiles de parachute

`Canopy` (`skin.rs`) propose huit toiles : Classique est le sprite `parachute` de `props.sfs`, les sept autres sont les sprites `canopy_*` de `skins.sfs`. Chaque toile garde image par image les cordes (`i`), le contour (`k`) et la transparence de `parachute` : seul l'intérieur change (test `every_canopy_keeps_the_strings_and_outline`). Équipe, Rayures et Damier prennent la couleur d'équipe. Les caisses gardent `parachute`, et les teintes saisonnières et la neige ne s'appliquent qu'à Classique.

## Régénérer les icônes

Les icônes d'interface sont uniquement des icônes Lucide (licence ISC). Les SVG d'origine et la licence sont dans `crates/sf-assets/vendor/lucide/` ; `Icon::lucide_name` donne le nom de fichier de chaque icône.

1. Lire la dernière version de `lucide-static` sur le registre npm, télécharger l'archive dans un dossier temporaire neuf et l'extraire avec `tar`, sans rien exécuter du paquet.
2. Copier dans `vendor/lucide/` le fichier `icons/<nom>.svg` de chaque nom utilisé et le fichier `LICENSE`, rien d'autre. Si Lucide a renommé une icône, mettre à jour `Icon::lucide_name` et la liste `LUCIDE_NAMES` de `tests/suite/icons.rs`.
3. Lancer `cargo run -p sf-assets --example rasterize_icons` (resvg, traits de 1,5 en 24x24 donc 1 px à l'échelle 16/24, décalage d'un demi-pixel, pixel d'alpha 96 ou plus = encre ; sortie identique octet pour octet), puis `cargo test -p sf-assets` et regarder `icons.png`.
4. Mettre à jour la version dans `web/src/lib/credits.ts`.

## Sons

Chaque preset de `Sfx` décrit un `SynthParams` lu dans `sounds.sfx` (table analysée une fois). `Sfx::wav()` rend un WAV mono 44 100 Hz, PCM 16 bits, déterministe (bruit d'un xorshift local seedé), au plus 2,5 s ; les paramètres hors limites sont ramenés dans leur intervalle. L'empreinte FNV-1a du WAV de chaque son est verrouillée par `tests/suite/sounds.rs`. Sur le web l'audio démarre au premier geste de l'utilisateur.

## Crédits

La page `/credits` du site liste chaque source (police Pixelify Sans, icônes Lucide, dépendances Rust et web) et la licence de chacune ; chaque projet n'a qu'une entrée, dont `packages` nomme les paquets quand ils portent un autre nom ; `web/src/lib/credits.ts` en est la source et son test échoue si une dépendance directe manque ou si une adresse ou un paquet est cité deux fois. Les archives de release ne contiennent plus de fichier de crédits : tout passe par la page.
