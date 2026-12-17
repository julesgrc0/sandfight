# Sand Fight - Conception

Ce document fixe le quoi et le pourquoi du jeu.

## 1. Intention

Sand Fight est un jeu d'artillerie 2D au tour par tour, en pixel art, joué en pair-à-pair. Tout le terrain est une simulation de matériaux en temps réel (sable, roche, eau, lave, acide, feu...) et ce sont les joueurs qui fabriquent la carte.

Déroulement d'une manche :

1. L'hôte crée la partie et choisit les réglages ; les autres rejoignent avec un code ou un lien.
2. Construction : chaque joueur reçoit une bande verticale de la grille et y dessine son terrain à la souris avec les matériaux autorisés, sans voir les zones des autres.
3. Révélation : la carte complète est assemblée, la simulation démarre et les matériaux se mettent en place (sable qui tombe, eau qui coule, lave qui brûle le bois...).
4. Largage : un avion de transport traverse la carte et largue, dans l'ordre de son vol, les unités de tous les joueurs à des positions aléatoires ; la manche impaire vient de la gauche, la paire de la droite, et le tour commence quand tout le monde a touché le sol.
5. Combat au tour par tour : l'unité active se déplace, vise et tire ; le terrain se détruit et continue de vivre (éboulements, coulées, incendies).
6. La manche se termine quand un seul joueur a encore des unités vivantes. Le match se joue en N manches gagnantes.

Inspiration : le genre de Worms (unités qui détruisent le décor, vent, caisses, tour par tour). Sand Fight ne reprend ni ses personnages, ni son art, ni ses noms, ni ses armes emblématiques : unités, armes et visuels sont originaux.

Ce qui rend le jeu unique :

- la carte est co-construite à l'aveugle et découverte au lancement ;
- des armes injectent des matériaux dans la simulation (bombe de sable pour ensevelir, bombe d'eau, cocktail de lave, fiole d'acide) ;
- le terrain vit pendant tout le combat.

## 2. Objectifs, non-objectifs, anti-objectifs

Objectifs v1 :

- Plateformes : Web (wasm), macOS, Windows, Linux. iOS et Android plus tard : aucune hypothèse desktop dans les crates de logique, entrées abstraites en actions, UI utilisable au tactile.
- 2 à 8 joueurs en ligne, 1 à 4 unités par joueur, plus un mode local (hot-seat) et un bac à sable hors ligne.
- Rejoindre avec un code de 6 caractères, un lien `sf://join/CODE` ou un lien web `https://<site>/#join=CODE`.
- Le serveur gratuit ne sert qu'à la mise en relation ; ensuite tout passe en direct entre pairs.
- Réglages de l'hôte : taille de grille, matériaux disponibles, joueurs max, unités par joueur, points de vie, armes, caisses, durée de construction, durée de tour, vent, dégâts de chute, budget de construction, nombre de manches, mort subite.
- Simulation à 60 ticks/s fluide jusqu'à 1280x648 cellules.
- Tout le code de logique est testé (unitaires, propriétés, intégration réseau simulée, déterminisme natif contre wasm) et mesuré (benchmarks).

Non-objectifs v1 : matchmaking public, comptes, classements, anti-triche, serveur TURN payant, rollback netcode, migration d'hôte, spectateurs.

Anti-objectifs (échec même si le reste fonctionne) :

- une désynchronisation silencieuse entre joueurs : toute divergence est détectée et corrigée ;
- dépendre d'un serveur pendant la partie ;
- une ressemblance directe avec Worms ;
- un asset dont la licence n'est pas claire ;
- un terrain qui gèle le jeu (simulation qui dépasse son budget de temps).

## 3. Contraintes

- Rust uniquement : toolchain 1.100.1, édition 2024. Exception unique et minimale : `crates/sf-app/js/sf_net.js`, bibliothèque JS emscripten qui expose WebSocket et RTCPeerConnection au wasm. Ces API n'existent qu'en JS dans le navigateur et raylib impose la cible `wasm32-unknown-emscripten` (donc pas de wasm-bindgen).
- Rendu, fenêtre, entrées, audio : raylib via la crate `raylib` 6.0.0.
- UI : raygui (fourni par raylib-rs) avec un style et une police pixel, plus une couche maison pour le HUD.
- Règles du dépôt (CLAUDE.md) : aucun commentaire dans le code, les tests, les scripts et la configuration ; ASCII plus accents français uniquement ; aucune icône en caractère Unicode.
- Assets : CC0, OFL ou créés pour le projet ; chaque source est tracée dans `assets/CREDITS.md`.

## 4. Approches envisagées et choix

### 4.1 Modèle réseau

- **A. Lockstep déterministe, hôte autoritaire (retenu).** Seules les entrées du joueur actif circulent ; la grille n'est jamais envoyée pendant le jeu. Exige un déterminisme strict : virgule fixe pour la physique, aléatoire par hash, ordre de mise à jour fixe.
- B. L'hôte diffuse l'état. Simple, mais la grille (jusqu'à 500 000 cellules en mouvement) coûte trop de bande passante.
- C. Rollback (GGRS). Masque la latence mais impose de sauvegarder la grille à chaque tick ; inutile en tour par tour.

Filet de sécurité : checksum de l'état toutes les 60 ticks ; en cas d'écart, l'hôte envoie un snapshot compressé (le principe de B, rarement).

### 4.2 Topologie et mise en relation

- **Etoile autour de l'hôte et serveur PeerJS public (retenu).** 0.peerjs.com est gratuit, sans compte ni déploiement, et sert de simple relais de messages de signalisation. L'hôte s'enregistre sous l'identifiant `sandfight-v1-<CODE>` : le code court suffit pour le trouver. Les messages de jeu passent ensuite par les DataChannels et l'hôte relaie entre clients.
- Maillage complet : N(N-1)/2 connexions, plus de risques NAT, ordre global plus difficile.
- Serveur maison uniquement : il faut l'héberger.
- Echange manuel de SDP par lien : deux copier-coller aller-retour, mauvaise expérience.

On écrit aussi `sf-signal`, un serveur Rust compatible avec le sous-ensemble PeerJS utilisé : tests d'intégration, dev hors ligne et auto-hébergement gratuit (Fly.io, Render) si le service public disparaît. Le lien `sf://join/CODE?s=hote:port` permet de choisir le serveur.

Mesures sur le service public (décembre 2026, détails dans `docs/research/webrtc.md`) : le serveur valide strictement le format PeerJS, donc le client n'envoie que des OFFER et ANSWER au format PeerJS (SDP réelle, données du jeu dans `metadata`) et un HEARTBEAT toutes les 5 s. ICE sans trickle : aucun CANDIDATE. Le joueur qui rejoint envoie l'offre, l'hôte répond. Aucune file d'attente : une offre vers un hôte absent revient aussitôt en EXPIRE. L'admission (salon plein, version) passe par le DataChannel une fois ouvert. Les trames sont limitées à 20000 octets, et environ 180 connexions en 10 minutes depuis une même adresse valent un bannissement d'une heure : reconnexion avec attente exponentielle (1 s à 60 s), arrêt sur HTTP 429, et `sf-signal` seul en CI. `sf-signal` reproduit le comportement du service public pour que le même client fonctionne avec les deux.

### 4.3 WebRTC natif

webrtc-rs (crate `webrtc`, à épingler sur `=0.21.3`) : pur Rust, complet (ICE, STUN, TURN, mDNS, SCTP), vérifié de bout en bout en local. Il tourne dans un thread réseau dédié qui possède un runtime tokio ; la boucle de jeu lui envoie ses commandes par un canal non bloquant et lit ses événements avec `try_recv` à chaque frame. Le build web offre la même forme grâce à la bibliothèque JS emscripten (`sf_net_poll`), si bien que `sf-net` expose une seule API d'événements. Un seul canal de données négocié (id 0, ordonné, fiable), messages fragmentés à 16 Kio au plus (webrtc-rs annonce 64 Kio, Chrome 256 Kio). STUN : `stun:stun.l.google.com:19302` et `stun:stun.cloudflare.com:3478`. Aucun TURN gratuit ne fonctionne sans compte : TURN optionnel configurable par l'hôte ; un TURN hébergé (Cloudflare) passerait par `sf-signal`, qui délivrerait des identifiants temporaires. Écartés : str0m (pas de TURN, dépend d'aws-lc-sys) et datachannel (C++, CMake et OpenSSL). Premier test d'intégration à écrire : natif contre navigateur.

### 4.4 Simulation

- **Grille découpée en chunks 64x64 avec rectangles sales (retenu).** Seules les zones qui bougent sont mises à jour ; un chunk au repos ne coûte rien ; le découpage permet ensuite un parallélisme en damier (4 passes) sans perdre le déterminisme.
- Quadtree : utile pour d'immenses zones vides, mais accès cellule plus lent et mal adapté à une grille dense. Non retenu pour la grille. Les entités (moins de 100) n'ont pas besoin de structure spatiale.
- Mise à jour complète : triviale mais 500 000 cellules par tick.

### 4.5 Interface

- **raygui (retenu)** : fourni avec raylib, marche partout où raylib marche (web compris), styles chargeables.
- egui : très propre mais exige d'écrire un backend de rendu raylib.
- UI entièrement maison : trop coûteuse au départ ; on garde une couche maison pour le HUD de combat.

## 5. Architecture

Workspace Cargo, une responsabilité par crate :

| Crate | Rôle | Dépendances internes |
|---|---|---|
| `sf-core` | virgule fixe `Fx`, vecteurs, angles binaires, RNG et hash déterministes, rectangles, hasher d'état | aucune |
| `sf-sim` | grille, matériaux, règles de mise à jour, chunks et rectangles sales, peinture, explosions, particules, encodage, snapshots, couleurs | sf-core |
| `sf-game` | réglages, joueurs, unités, physique, armes, projectiles, tours, vent, caisses, dégâts, manches, bots | sf-core, sf-sim |
| `sf-net` | transport abstrait (mémoire, WebRTC natif, WebRTC navigateur), fragmentation, compression, signalisation PeerJS, codes et liens | aucune |
| `sf-session` | lobby, phase de construction, lockstep, checksums, resynchronisation, départs de joueurs | sf-game, sf-net |
| `sf-assets` | sprites au format texte, synthèse des sons, polices embarquées | sf-core |
| `sf-app` | binaire `sandfight` : écrans, rendu raylib, UI, entrées, audio, plateforme (liens sf://, presse-papiers), boucle web | toutes |
| `sf-signal` | serveur de signalisation compatible PeerJS | aucune |
| `xtask` | build web, build du site, bundle macOS, vérifications CI, déterminisme natif contre wasm | aucune |

Règle d'or : seuls `sf-app` et les backends de `sf-net` touchent à la plateforme. Simulation, jeu et session tournent sans fenêtre ni réseau, donc se testent en CI.

## 6. Simulation (sf-sim)

Cellule : 4 octets `{ mat, shade, life, flags }`. `shade` (0 à 3) est la variation de couleur tirée d'un hash à la création ; `life` sert aux matériaux éphémères (feu, fumée, vapeur) ; `flags` porte le bit d'horloge qui empêche une cellule de bouger deux fois dans le même tick.

| Matériau | Type | Comportement |
|---|---|---|
| Vide | - | - |
| Socle | statique | indestructible (bords, option de sol) |
| Roche | statique | dure |
| Terre | statique | tendre, se creuse facilement |
| Sable | poudre | tombe, forme des pentes, coule dans l'eau |
| Poudre noire | poudre | explose au contact du feu ou de la lave |
| Bois | statique | brûle |
| Glace | statique | fond en eau près du feu ou de la lave |
| Eau | liquide | s'étale, éteint le feu, se change en vapeur sur la lave |
| Huile | liquide | flotte sur l'eau, très inflammable |
| Lave | liquide lent | enflamme, fait fondre la glace, devient obsidienne au contact de l'eau |
| Acide | liquide | ronge les solides et se consume |
| Feu | éphémère | monte, se propage, devient fumée |
| Fumée | gaz | monte et disparaît |
| Vapeur | gaz | monte puis se condense en eau |
| Obsidienne | statique | produite par lave et eau, très dure |
| Corps | statique interne | silhouette des unités, invisible |
| Herbe | statique | tendre, brûle ; décor des cartes générées, absente du panneau de dessin |
| Feuillage | statique | très tendre, brûle vite ; houppiers des cartes générées, absent du panneau de dessin |
| Neige | poudre | légère, tombe et s'empile, fond en eau près du feu ou de la lave ; absente du panneau de dessin |

Mise à jour d'un tick :

- lignes du bas vers le haut, sens gauche-droite alterné à chaque tick ;
- poudres : bas, puis diagonales dans un ordre tiré au hash ; échange avec un liquide ou un gaz moins dense ;
- liquides : bas, diagonales, puis écoulement horizontal jusqu'à `dispersion` cellules ;
- gaz : haut, diagonales hautes, horizontal ; durée de vie ;
- réactions avec les voisins (feu, lave, acide, glace, poudre noire) ; une cellule qui peut encore réagir garde son chunk éveillé ;
- aléatoire uniquement par `hash32(x, y, tick ^ seed)` : aucun état de RNG partagé.

Chunks : 64x64, chacun avec un rectangle sale courant et un rectangle sale pour le tick suivant. Toute modification élargit le rectangle suivant du chunk, et des voisins quand elle touche un bord. Un chunk dont le rectangle est vide dort. Invariant testé : forcer le réveil de tous les chunks à chaque tick donne exactement le même état (le sommeil ne change jamais le résultat).

Explosions : retirent les cellules d'un disque selon leur dureté (bord irrégulier par hash), projettent une partie des débris en particules balistiques qui se redéposent, enflamment le bord et font détonner la poudre noire (événements `SimEvent::Explosion` remontés au jeu pour les dégâts).

Corps : avant chaque tick, la silhouette des unités est tamponnée en cellules Corps pour que le sable s'empile sur leurs têtes et que les liquides les contournent ; elles sont retirées après le tick.

Encodages : RLE des matériaux seuls pour les zones de construction et la carte initiale (les teintes se recalculent par hash) ; snapshot complet pour la resynchronisation, compressé en LZ4 par la couche réseau.

Rendu : la grille expose les rectangles modifiés depuis la dernière image et sait écrire les pixels RGBA d'un rectangle ; l'app ne téléverse que ces zones vers la texture.

## 7. Jeu (sf-game)

Réglages par défaut : grille moyenne 640x324 (petite 416x216, grande 864x432, immense 1280x648), 4 joueurs max (2 à 8), 2 unités par joueur (1 à 4), 100 PV, construction 90 s, tour 45 s, retraite 3 s après un tir, vent activé, dégâts de chute activés, 2 manches gagnantes, caisses normales, budget de construction illimité, mort subite après 20 tours (la lave monte du fond).

Zones de construction : la largeur de la grille est découpée en autant de bandes verticales que de joueurs. Chacun ne voit que sa bande ; les autres sont masquées par un brouillard animé. Pinceau rond de rayon 1 à 12, ligne continue entre deux positions de souris, gomme, compteur de budget.

Unités : boîte de collision 5x9, sprite 8x10. Marche (marches jusqu'à 3 cellules), saut avant, saut arrière, escalade (en l'air, tenir la direction face à un mur d'au moins la moitié de la hauteur de l'unité l'accroche ; elle monte d'une cellule toutes les 8 ticks tant que la direction est tenue, se hisse sur le rebord, se décroche en lâchant la direction ou saute en arrière avec le saut ; ni lave, eau ni unités ne sont escaladables), chute avec dégâts au-delà d'une vitesse seuil, ralenties dans les liquides, dégâts continus dans la lave, l'acide et le feu.

Bouée, lave et brûlure : une unité qui baigne dans l'eau (au moins 23 cellules d'eau sur ses 45) flotte automatiquement : elle remonte de 0,5 cellule par tick jusqu'à ce que ses 3 rangées du haut soient hors de l'eau, puis reste à la surface, la tête dehors. Elle nage à la vitesse de marche dans un liquide, peut sauter depuis la surface et tirer. Toute perte de PV subie dans l'eau (arme, explosion, chute) la fait couler pendant 60 ticks ; tant que sa rangée du haut est entièrement dans l'eau, elle prend 1 dégât de noyade par intervalle de 15 ticks (la noyade ne relance pas la plongée), puis elle remonte. La lave a un seuil de tolérance, compté sur les cellules de lave au contact de l'unité (boîte agrandie d'une cellule) toutes les 15 ticks : 1 à 4 cellules font 1 dégât, 5 à 19 cellules font 3 dégâts, 20 cellules et plus font 5 dégâts. La lave et le feu enflamment l'unité pour 90 ticks ; elle perd alors 1 PV par intervalle de 15 ticks tant qu'elle ne touche ni lave ni feu, et l'eau l'éteint aussitôt. Tant qu'elle brûle ou touche de la lave, l'unité fuit automatiquement : toutes les 20 ticks elle fait un petit saut vers la colonne sûre la plus proche (rayon de 48 colonnes, sol solide sous les pieds et, sur la largeur de l'unité plus une cellule de chaque côté, 9 rangées sans lave ni feu ; à égalité la gauche), sans cible elle saute sur place, et son entrée (joueur ou bot) est ignorée. L'eau, l'acide et la lave ne sont jamais un support : une unité qui arrive sur un bassin (chute ou marche) y entre, et dans l'eau elle se stabilise avec 3 rangées de tête hors de l'eau ; dans l'acide et la lave elle s'enfonce sans flotter. Une unité au sol dont au plus 2 des 5 colonnes sous les pieds sont un support solide et dont au moins 3 ont un liquide juste dessous glisse d'une cellule vers le liquide toutes les 4 ticks (SHORE_SLIP_TICKS) jusqu'à y entrer ; pas de glissade au-dessus du vide, en saut ni en parachute, ni quand le joueur pousse vers la terre ferme. Physique en virgule fixe 16.16, gravité 0.15 cellule par tick au carré, 60 ticks/s.

Armes de départ (noms originaux) :

| Arme | Effet |
|---|---|
| Roquette | projectile sensible au vent, explose au contact |
| Grenade | rebondit, mèche réglable de 1 à 5 s |
| Fusil | deux tirs instantanés, petits cratères |
| Dynamite | posée au sol, mèche 5 s, grosse explosion |
| Foreuse | creuse pendant 3 s ; sans direction elle creuse vers le bas, gauche ou droite creuse devant l'unité (qui peut marcher pour suivre le tunnel), haut creuse au-dessus ; la roche mère reste intacte |
| Frappe aérienne | un chasseur arrive dans le dos du tireur et lâche 5 missiles de son ventre sur la colonne visée |
| Bombe de sable | libère une masse de sable (ensevelir) |
| Bombe d'eau | libère de l'eau |
| Cocktail de lave | libère de la lave |
| Fiole d'acide | libère de l'acide |
| Téléporteur | déplace l'unité vers un point libre |
| Mine | se pose, s'arme en 2 s, explose à proximité |
| Mur de roche | trace un segment de roche (pont, abri) |
| Coup de poing | corps à corps, projette l'adversaire |

Tour : début (caméra sur l'unité, vent tiré), action en temps limité, un tir par tour, retraite, attente que projectiles et unités se stabilisent (6 s au plus), puis joueur suivant (rotation des joueurs vivants et de leurs unités). Caisses : chance à chaque début de tour, larguées par un avion cargo qui traverse la carte puis parachutées, elles donnent des munitions ou des soins.

Déroulé déterministe : `Game::step(&TickInput)` à 60 Hz ; l'entrée ne contient que l'intention du joueur actif (boutons maintenus, angle de visée, arme, cible, mèche). Toute la partie, grille comprise, est sérialisable pour les snapshots.

Génération de carte : le réglage Terrain vaut Généré (défaut de la partie locale) ou Dessiné. En mode Généré, aucune phase de construction : `mapgen::generate(réglages, joueurs, graine)` produit la carte, uniquement en entiers (bruit de Perlin 1D et 2D en virgule fixe 16.16, gradients tirés de `hash32`, courbe quintique, fBm à deux à quatre octaves), donc identique en natif et en wasm. Le relief (fBm 1D) tient entre 35 % et 75 % de la hauteur depuis le haut, le ciel reste vide ; couches Socle (2 lignes), Roche (frontière bruitée), Terre, peau selon le biome (herbe sur les pentes douces, sable sur les plages et dans le désert, glace dans le biome froid) ; lacs (un à trois sur une grande carte) creusés à rives en pente douce, sans mur de plus de 6 cellules, puis remplis jusqu'au niveau du bord le plus bas ; grottes en tunnels larges et peu denses (bande étroite autour de zéro d'un bruit 2D, 12 à 16 % de vide sous la surface) jamais à moins de 8 cellules de la surface, un à trois bassins de lave locaux au fond des grottes profondes une carte sur deux ; poches de poudre noire et d'huile dans la roche ; décor : touffes d'herbe haute de 1 à 3 cellules (fréquentes en tempéré, rares sur la glace, absentes du désert), arbres (tronc de 2 à 3, houppier de feuillage), un à trois bunkers de roche, plateformes ou ponts de bois. Trois biomes tirés par la graine : tempéré, désert, glacé. À chaque manche suivante, la carte est regénérée avec une graine dérivée de celle du monde et du numéro de manche.

Île, mer et tunnels (mode Généré) : la carte est une île entourée d'eau. Le niveau de la mer est à 80 % de la hauteur (`mapgen::sea_level`) ; de chaque côté, une mer ouverte de 6 à 9 % de la largeur (tirée par côté) précède une côte de 12 % de la largeur dont la pente ne dépasse pas 3 cellules par colonne (une unité la gravit à pied) et qui rejoint le relief depuis un fond marin à 92 % de la hauteur ; les trois premières rangées de sol de la côte et de la mer sont du sable là où la pente ne dépasse pas une cellule par colonne (angle de repos), de la terre ailleurs, et la mer du biome froid porte un couvercle de glace de deux rangées. Les lacs, bunkers, plateformes et arbres restent à l'intérieur de l'île, loin de la ligne d'eau. Les grottes ne s'approchent jamais à 5 cellules d'une eau, d'une glace posée sur l'eau ou d'une lave. Chaque galerie d'au moins 40 cellules est reliée aux autres par un arbre couvrant de tunnels de 7 sur 11 cellules, toujours à au moins 6 rangées sous la surface, qui progressent toujours dans le même sens horizontal de leur départ vers leur arrivée, sans jamais faire demi-tour. Si l'écart vertical est au plus égal à l'écart horizontal, le tunnel est une rampe de pente 1 au plus (45 degrés), au sol pavé. Sinon il enchaîne des rampes et des puits d'escalade : un puits fait 9 colonnes de large et 20 rangées de haut au plus, sa paroi (de terre ou de roche) va sans interruption du sol du bas au sol de la sortie, la sortie du haut offre 11 rangées de hauteur libre et le palier du bas est plat ; l'unité y redescend en tombant (au plus 25 rangées sans dégâts) et en ressort en sautant vers la paroi et en s'y accrochant. Une liaison qui ne tient pas dans les colonnes disponibles, croise un tunnel plus ancien à un niveau différent ou touche l'eau est abandonnée. Les galeries qu'aucun tunnel ne rejoint et où aucune unité ne peut aller sont comblées de terre ou de roche, et les sols des grottes sont nivelés (marche de 3 cellules au plus entre colonnes voisines) pour qu'une unité puisse toujours remonter. De 1 à 4 entrées (une par secteur de largeur) relient la surface à ce réseau par une rampe à 45 degrés qui descend jusqu'à la profondeur de couverture puis rejoint une galerie par le même type de tunnel, loin des lacs ; le sable autour d'une entrée devient de la roche pour ne pas la combler. Les largages d'unités et de caisses se font au-dessus de l'île (`spawn::land_span`), jamais au-dessus de la mer.

Saisons : réglage Saisons, réservé au terrain Généré (un terrain Dessiné force Désactivées dans `sanitized()`). Valeurs : Désactivées, Au fil de la partie, ou une saison fixe (Printemps, Été, Automne, Hiver). En mode Au fil de la partie, la partie commence au printemps et la saison avance toutes les `SEASON_TURNS` (3) tours joués, en boucle, uniquement au début d'un tour ; une nouvelle manche repart du printemps. `Game::season()` donne la saison courante et `GameEvent::SeasonChanged` est émis au début de la partie et à chaque changement. L'état de saison fait partie de `Game` (sauvegarde et hachage). Effets sur le terrain, déterministes (pas de `Rng` de la partie : `hash32(tick, colonne)`), pendant les phases de tour : à chaque tick, 4 colonnes sont tirées et seule leur surface (première cellule non vide depuis le haut) est traitée. Hiver : l'eau de surface gèle, un flocon de neige apparaît en haut de la colonne avec une chance sur 128 et tombe comme une poudre. Printemps : la terre nue à l'air libre se couvre d'herbe (1 chance sur 8). Été : la glace et la neige de surface fondent en eau (1 chance sur 4). Automne : la cellule de feuillage de surface disparaît (1 chance sur 16), les feuilles qui tombent sont dessinées côté rendu. Côté rendu : plus aucune particule plein écran ; ce sont les assets eux-mêmes qui changent. Le ciel est un ciel de jour en quatre bandes fixées par look (un ciel du soir pour Halloween, Noël et le Nouvel An), la palette de rendu des matériaux change (herbe, feuillage, bois, eau, sable, terre) avec des accents posés par hash de position (fleurs au printemps, feuilles tombées en automne, neige en hiver), et les sprites sont recolorés ou habillés (caisses, parachutes, avions, chapeau de neige ; les soldats ne portent aucun accessoire saisonnier). Printemps : herbe vive fleurie, feuillage clair, eau limpide. Été : herbe dorée, feuillage sombre, sable chaud. Automne : herbe fanée avec feuilles tombées, feuillage orange et rouge, bois sombre, eau grise. Hiver : herbe givrée et neigée, sapins enneigés, eau froide, terre et sable ternes. Fêtes (la fête vient toujours du calendrier, même quand la saison vient de la partie) : Noël et Nouvel An (guirlandes rouges et or ou or et blanc dans le feuillage), Halloween (herbe piquée d'orange et de gris), Pâques (herbe piquée de bleu clair et d'or), fête nationale (herbe piquée d'or et de bleu), Saint-Valentin (guirlandes rouges et roses). En partie, la saison vient de la partie ; sans saison de partie (bac à sable, éditeur, accueil), elle vient de la date. Bannière à chaque changement et indicateur de saison à côté du vent.

Bots : IA pour le mode local (jamais en ligne : un seul pair les calcule) et les tests d'endurance. Machine d'état Assess, Collect, Reposition, Aim, Fire, Retreat, EndTurn. Un bot évalue son environnement (eau plus profonde que la tête, lave, acide, mines, bords et mer, chutes dangereuses, montée de la lave) avant de bouger ou de tirer. Il ne tire jamais si la simulation du tir tue une unité de son camp, blesse son camp sans toucher l'adversaire ou explose à moins de rayon + 2 cellules d'une unité de son camp (lave et acide : 40 cellules, car la coulée s'étale), et vérifie son tir réel (bruit de visée compris) juste avant de tirer. Il ne finit aucun déplacement, saut ou téléportation dans l'eau profonde, la lave, l'acide, sur une mine, au bord de la carte ou après une chute dangereuse. Sans tir solide ou loin de l'adversaire (plus de 120 cellules), il avance ; après deux tirs sans dégât il avance aussi. Sous 25 % de santé face à un adversaire en meilleure forme et sans tir qui tue, il cherche une couverture. Il ramasse les caisses accessibles et quitte une unité en feu ou sous l'eau sans attendre.

## 8. Réseau et session

Code de salon : 6 caractères parmi `ABCDEFGHJKLMNPQRSTUVWXYZ23456789` (sans 0, O, 1, I). Identifiant PeerJS de l'hôte : `sandfight-v1-<CODE>` ; d'un joueur : `sandfight-v1-<CODE>-<8 hex>`. Liens acceptés : `sf://join/CODE`, `sf://join/CODE?s=hote:port`, `https://<site>/#join=CODE`, ou le code seul.

Connexion : le joueur ouvre la signalisation et envoie une offre SDP complète (ICE non-trickle, attente de fin de collecte avec délai maximal) à l'hôte, qui répond. Un DataChannel fiable et ordonné par client. STUN publics par défaut, TURN configurable.

Messages (postcard, version de protocole dans `Hello`) : `Hello`, `Welcome`, `Reject`, `LobbyState`, `StartBuild`, `ZoneSubmit`, `MatchStart`, `Input`, `Frame`, `Checksum`, `Resync`, `RoundEnd`, `Ping`, `Pong`, `Chat`, `SetSkin`, `Leave`. Au-delà de 16 Ko un message est fragmenté ; les gros contenus (zones, carte, snapshot) sont compressés en LZ4.

Lockstep : l'hôte est l'horloge. A chaque tick il émet `Frame { tick, input }` avec la dernière entrée reçue du joueur actif (boutons maintenus) et les actions ponctuelles en file (tir, changement d'arme...) appliquées une seule fois. Chaque pair applique les frames dans l'ordre ; un client en retard rattrape en enchaînant plusieurs ticks par image. Toutes les 60 ticks, chaque client envoie son checksum ; en cas d'écart l'hôte envoie `Resync` (snapshot compressé).

Terrain généré en ligne : l'hôte saute `StartBuild` et `ZoneSubmit`, génère la carte et diffuse directement `MatchStart` ; les clients, encore au salon, reconstruisent le jeu depuis le snapshot et les réglages reçus avec `LobbyState`. Chaque pair régénère de la même façon les cartes des manches suivantes.

Construction en ligne : chaque client peint localement dans sa bande ; à la fin du temps (horloge de l'hôte) il envoie `ZoneSubmit` (RLE). L'hôte assemble et diffuse `MatchStart { carte, seed }`. Personne ne reçoit les zones des autres avant le lancement.

Départ d'un joueur : ses unités sont retirées (ou confiées à un bot si l'hôte le choisit). Départ de l'hôte : la partie se termine (v1).

## 9. Application (sf-app)

Ecrans : menu principal (Jouer, Réglages, Quitter), sous-menu Jouer (Locale, En ligne, Bac à sable, Retour), sous-menu En ligne (Héberger, Rejoindre, Retour), partie locale et salon hôte, salon client, construction, combat, pause, fin de manche, fin de match, réglages.

Interface : le menu principal ouvre le sous-menu Jouer (Locale, En ligne, Bac à sable) ; Échap ou Retour ramène d'un écran de ce sous-menu vers lui, et d'un salon ou du formulaire en ligne vers le sous-menu En ligne. La carte de l'accueil et du sous-menu Jouer est centrée verticalement comme les autres menus. Sur écran compact (moins de 240 unités de haut ou 360 de large, donc les téléphones), la partie locale et le salon hôte n'ont qu'une barre du haut (Retour, titre, Lancer) et deux onglets, Joueurs et Règles, dont les boutons forment des grilles de deux colonnes ; les règles sont des boutons cycliques. Le bac à sable a un bouton Retour en tête du panneau (une icône à côté du bouton de dépli quand le panneau est replié) qui équivaut à Échap. Les réglages ont quatre onglets : Général (Volume Coupé, 25, 50, 75 ou 100 %, défaut 75 % ; commandes tactiles ; opacité ; afficher les performances), Graphismes (préréglages puis Limite d'images, Synchro verticale, Particules, Animations, Secousses, Interpolation, Lumière explosions, Brouillard animé, Mise à jour terrain), Clavier et Manette ; Par défaut réinitialise l'onglet courant. La partie locale et le salon hôte forment deux blocs titrés, Joueurs et Règles, côte à côte quand la largeur le permet (ou quand une colonne ne tient pas en hauteur) et empilés sinon, avec le titre centré au-dessus, des cartes alignées de même hauteur et Lancer et Retour centrés sous les deux ; le panneau des réglages épouse les lignes de l'onglet courant et reste centré verticalement.

Style : cartes (fond panneau, bordure de 2 unités, ombre noire dure de 4 unités, 2 à l'échelle 1) ; boutons dessinés par une fonction commune (fond bouton, bordure sombre, ombre de 2 unités ; survol : bordure accent et fond plus clair ; appui : décalage sur l'ombre qui disparaît et fond orange ; désactivé : texte atténué sans ombre ; bouton principal en accent ; focus manette ou clavier : bordure accent épaisse) ; bascules et sélecteurs assortis ; curseur à piste fine et poignée carrée ombrée ; titres accent avec ombre portée noire ; icônes Lucide à gauche des entrées du menu principal. Le HUD de combat garde son dessin propre.

Fond des menus : un monde sf-sim de 416x216 généré par `mapgen::generate` (graine tirée au lancement) reçoit une pluie de sable (2 grains par tick, 4000 au plus), simulé à pas fixe, affiché en plein écran à l'échelle entière qui couvre l'écran (filtre point, recadrage centré) sous un voile à 60 % de la couleur de fond. Animations désactivées : image figée ; préréglage Économie : 30 Hz.

Carte vivante du fond : le fond du menu principal est une vraie carte générée (`mapgen::generate`, Petite 416x216, 2 joueurs, graine du lancement), avec les personnages et les avions du jeu (mêmes sprites, couleurs de `Team::ALL`). Un cycle Calme (10 s), Alerte (2 s), Raid (12 s), Accalmie (3 s), Reconstruction (16 s au plus), Fête (3 s) se répète. Pendant le Calme, un avion cargo largue une caisse sous parachute que le premier habitant atteint ramasse. Pendant le Raid, 2 ou 3 avions de frappe lâchent chacun 5 à 7 missiles qui creusent la carte (explosion de rayon 5) ; les habitants (8, 6 en Économie) ne meurent jamais, courent loin du missile le plus proche, nagent vers la rive dans l'eau, puis reconstruisent la carte avec un mur de roche en main jusqu'à retrouver la copie d'origine, et fêtent le résultat avec une bulle. Le ciel suit la saison du thème du calendrier.

Rendu : la grille vit dans une texture de sa taille (filtre point) mise à jour par rectangles sales et affichée par une caméra 2D (zoom entier de 1x à 6x, déplacement, suivi de l'unité active et des projectiles). Sprites et particules à l'échelle de la grille ; UI à la résolution de l'écran avec une police pixel en facteur entier.

Réactions des personnages : purement visuelles (rien ne change dans la simulation, l'état ni le réseau). Une réaction par unité, choisie par priorité (Blessé, Noyade, Chaud, Peur, Froid, Moquerie, Rire, Joie, Tristesse, Soulagement, Étourdissement, Sueur) : une nouvelle réaction remplace la courante si elle est au moins aussi prioritaire ou si la courante est finie. Déclencheurs d'événements : explosion proche sans dégât (peur, parfois soulagement), dégât (blessé, ou étourdi après une chute), tir jugé raté (le tireur est triste, un ou deux ennemis se moquent), touché (le tireur est content), tir ami (le tireur dit Oups), mort d'un coéquipier (tristesse), caisse ramassée (joie), téléportation (étourdissement), mort subite et mine (peur). Déclencheurs d'état : tête sous l'eau (noyade), feu, lave ou acide à proximité (chaud), sortie de l'eau ou immobilité de 3 s sur la neige (froid), 25 PV ou moins (sueur). Une unité morte ou en parachute ne réagit pas. Une bulle d'émoticône apparaît en haut à droite de la tête, avec une réplique facultative : trois répliques au plus à l'écran, une toutes les 4 s par unité, fondu sur les 0,3 dernières secondes.

Bulles des joueurs : le réglage Général > Bulles des joueurs (désactivé par défaut) affiche ou masque les bulles et répliques automatiques des unités des joueurs humains, locaux ou distants ; leurs poses restent, les bots parlent toujours. Les répliques viennent de listes d'au moins six phrases et un tirage évite les six dernières dites (toutes unités confondues).

Messages rapides : la touche T (clic du stick droit R3 à la manette, bouton de discussion en haut au centre en tactile) ouvre une liste de huit messages (Bravo, Bien joué, Raté, À côté, La prochaine fois, Oups, Merci, Bonne chance), choisis au clic ou au toucher, avec les touches 1 à 8, ou avec Haut, Bas puis Tir ou Saut ; Échap, la touche de discussion ou Rond ferment la liste, et aucune commande de jeu n'est envoyée tant qu'elle est ouverte. Le message s'affiche 3 s en bulle au-dessus de l'unité de l'expéditeur, ou sous la forme "nom : message" en haut à gauche pendant 4 s s'il n'a plus d'unité. Deux secondes séparent deux messages d'un même joueur.

Spectateur : le joueur regarde quand il n'a plus d'unité vivante (en ligne : son index ; en local : aucun siège humain) ou pendant le tour d'un bot ou d'un joueur distant ; pendant un largage ou une résolution sans joueur actif, il garde l'état précédent. Il n'a alors ni menu des armes, ni touche de jeu, ni mèche, et le pavé tactile est masqué (le bouton Pause reste). Une barre en bas au centre remplace la carte d'arme : précédent, libellé (Caméra auto, Joueur n dans sa couleur, Caméra libre), suivant et un oeil. Gauche et Droite (clavier, manette, chevrons) passent d'un joueur vivant à l'autre en boucle ; Tir, Saut ou l'oeil rendent la caméra automatique ; glisser (clic gauche ou droit, un doigt sur le terrain, deux doigts) déplace la caméra et la laisse libre, sans retour automatique ; molette, pincement et touches de zoom marchent dans tous les modes. Au début du tour du joueur local, la caméra redevient automatique.

Apparences : chaque joueur choisit une couleur parmi les 8 de l'équipe, un couvre-chef (Casque, Casquette, Bonnet, Haut-de-forme, Bandeau, Couronne, Béret, Casque de chantier), une visière (Fumée, Azur, Or, Rubis, Lunettes) et une tenue (Sable, Forêt, Marine, Neige, Brique, Acier). C'est purement cosmétique : rien ne change dans la simulation, l'état ni le hachage. Hors ligne, chaque siège de la partie locale garde son apparence dans les réglages (par défaut la couleur de son rang, Casque, Fumée, Sable) ; en ligne, l'apparence du profil est envoyée dans `Hello`, modifiable au salon par `SetSkin` (ignoré une fois la partie lancée), et l'hôte rediffuse `LobbyState`. Chaque pair résout les couleurs identiques de la même façon : dans l'ordre des sièges, une couleur déjà prise devient la première couleur libre de la liste. L'écran Apparence (bouton Apparence des sièges, des salons et du formulaire Rejoindre) montre un aperçu animé de la pose de repos, une rangée de 8 pastilles de couleur et trois lignes à flèches pour le couvre-chef, la visière et la tenue ; Aléatoire tire une apparence différente, Valider l'enregistre, Retour ou Échap l'abandonne. Sur écran compact, l'écran tient dans une barre Retour, Apparence, Valider avec l'aperçu à gauche. L'ordre de composition d'un sprite d'unité est : couleur d'équipe, tenue, visière, saison (aucun accessoire sur les soldats), puis couvre-chef posé au sommet du casque, dans une marge de 4 cellules au-dessus du sprite. La tombe ne reçoit que la couleur et la saison.

Entrées : une couche d'actions (gauche, droite, saut, viser, tirer, choisir une arme, cible, caméra) alimentée par le clavier, la souris et plus tard le tactile.

Audio : sons synthétisés au démarrage (aucun fichier), volume réglable ; sur le web, l'audio démarre au premier clic.

Plateforme : lien sf:// enregistré par l'application (registre Windows HKCU, fichier .desktop sous Linux, Info.plist du bundle macOS avec gestion de l'Apple Event d'URL) ; sur le web le code arrive par `#join=CODE`.

### 9.1 Décor de l'île

- Derrière le terrain, dans l'ordre : ciel en quatre bandes (chaque raccord est un damier de deux rangées, les bandes viennent de la table des ciels (`look.rs`), s'éclaircissent vers l'horizon et finissent orangées à Halloween et rosées à la Saint-Valentin), îles lointaines (parallaxe 0,2), mer lointaine (horizon clair, deux bandes de teintes moyennes, fond sombre, au plus 32 reflets qui changent toutes les demi-secondes), nuages lointains (parallaxe 0,45, transparents, sans interaction), nuages proches, oiseaux et flotteurs, puis le terrain.
- Les nuages proches dérivent avec le vent (0,8 cellule par seconde vers la droite plus 5 fois le vent normalisé) et reviennent par l'autre bord. Un nuage à 16 cellules ou moins d'un avion se disperse en 3 à 5 bouffées qui s'écartent de la ligne de vol et s'effacent en 1,5 s ; un nouveau nuage arrive du bord au vent 8 à 14 s plus tard.
- Les oiseaux suivent le look : mouettes (printemps, été, Pâques, fête nationale), oies en V (automne), chauves-souris (Halloween), rien en hiver, à Noël, au Nouvel An et à la Saint-Valentin. Au plus deux vols à la fois. Une explosion à 30 cellules ou moins fait fuir un oiseau pendant 1,5 s, à vitesse double, vers le haut. Bateaux (été, fête nationale) et banquises (hiver, Noël, Nouvel An) flottent sur la mer ouverte.
- Les grottes et les tunnels montrent une paroi de roche sombre (Rock à 40 %) au lieu du ciel : toute cellule vide sous la première cellule qui bloque le ciel de sa colonne. Le bois, les feuilles, l'herbe, la neige, la fumée, la vapeur, le feu et les corps ne bloquent pas le ciel. Une cellule ne compte que si elle est solide (roche, terre, sable posé, glace, obsidienne, roc de fond, poudre) et suivie d'au moins 3 cellules solides dans la colonne : un pixel isolé, un grain en chute et la pluie ne projettent aucune ombre, les liquides non plus.
- Les points de vie au-dessus des unités ont un contour d'un pixel de police quel que soit le zoom et une couleur d'équipe éclaircie (35 % de blanc) pour rester lisibles sur les ciels de jour.
- Réglages : le niveau de particules divise par deux (arrondi au-dessus) les nuages, les oiseaux et les flotteurs ; à Aucune il ne reste que la moitié des nuages proches, sans bouffées. Sans animations, rien ne bouge et aucun oiseau ne vole.
- Le décor est visuel seulement : il n'entre ni dans l'état du jeu ni dans le hachage et utilise son propre générateur de hasard. Il est actif en combat et sur l'accueil, pas dans le bac à sable ni en construction.

### 9.2 Eau, liquides et effets

- L'eau du terrain a exactement les couleurs de la mer du décor du look courant : une couleur de corps unique (sans bruit ni accent), la cellule d'eau la plus haute de chaque colonne (au contact du vide) prend la couleur de l'horizon, et les cellules à 25 cellules ou plus sous la surface prennent la couleur du fond.
- L'eau est écrite avec une opacité de 190 sur 255 et la lave de 220 : la paroi des grottes et le décor se voient légèrement derrière. Une unité dans un liquide reçoit en plus un voile sur les rangées qui sont dans le liquide (eau : couleur du corps à 140, lave : couleur de lave à 120).
- Une unité qui entre dans l'eau, ou une explosion qui touche la surface, lance une onde : deux arcs clairs qui s'éloignent à 12 cellules par seconde pendant 0,8 s en s'estompant. Une unité qui flotte et se déplace laisse une petite ride toutes les 0,4 s. Au plus 32 ondes ; aucune sans animations ni avec des particules à Aucune.
- Une unité qui flotte porte une bouée de 7 x 3 pixels (deux pixels rouges, deux blancs, en alternance) à hauteur de la ligne de surface de l'eau (à travers le corps), dessinée après le voile ; elle est portée dès que l'unité est au sol dans l'eau, même si le drapeau de surface vient de retomber ; elle balance d'un pixel toutes les 0,5 s si les animations sont actives.
- Les PV au-dessus des personnages, les nombres de dégâts flottants et le texte des bulles de discussion sont dessinés à l'échelle d'interface courante (au moins 1), contour d'un pixel de police ; la bulle de réaction et le repère d'équipe se placent par rapport au rectangle de l'étiquette.
- Sur écran tactile, chaque bouton de menu mesure au moins 44 pixels CSS de haut avec au moins 8 pixels CSS entre deux boutons (échelle d'interface 2 pour un côté court d'au moins 340 pixels CSS).
- Une unité qui brûle émet 2 ou 3 flammes orange et jaunes toutes les 0,1 s (1 seule avec des particules réduites, aucune à Aucune) pendant 0,4 s et prend une teinte orangée de 25 %.
- Quand un avion traverse des bouffées de nuage (à 16 cellules ou moins), ces bouffées sont aussi dessinées devant lui, à demi transparentes.

## 10. Assets

- Sprites : format texte maison `.sfs` (grilles de caractères sur une palette partagée de 32 couleurs), versionné et lisible, converti en textures au démarrage ; couleurs d'équipe par substitution des clés `1`, `2`, `3`.
- Police : police bitmap originale dessinée pour le jeu dans le même format texte, couvrant l'ASCII et les accents français.
- Icônes d'interface : uniquement des icônes Lucide (licence ISC), SVG vendorisés puis convertis en masques pixel 16x16 par un outil de développement. Le contenu du jeu (personnages, armes, projectiles, caisses, effets, cadres d'interface) reste en pixel art original.
- Sons : synthèse procédurale de type sfxr écrite en Rust (explosions, tirs, sauts, éclaboussures, interface), rendue en WAV au démarrage.
- Tous les assets sont embarqués dans le binaire : aucun système de fichiers à gérer, idéal pour le web et le mobile. Des planches PNG de contrôle sont produites par `cargo run -p sf-assets --example contact_sheet -- target/sheets`.

## 11. Performance

Budgets (machine de référence : Apple M4) :

| Mesure | Natif | Web |
|---|---|---|
| tick de simulation 640x360, pire cas (tout en mouvement) | < 4 ms | < 8 ms |
| tick de simulation, monde au repos | < 0.2 ms | < 0.4 ms |
| image complète (simulation et rendu) en combat | < 8 ms | < 16 ms |
| mémoire | < 200 Mo | < 256 Mo |

Mesures : benchmarks criterion (`cargo bench -p sf-sim`), profil `profiling` (release avec symboles) et samply, compteurs en jeu (F3 : temps de tick, chunks actifs, texels téléversés). Résultats consignés dans `docs/PERF.md` à chaque passe.

## 12. Qualité

- Tests unitaires et de propriétés (proptest) dans chaque crate de logique.
- Tests de session complets en mémoire : hôte et clients avec latence et gigue simulées, comparaison des checksums.
- Déterminisme multiplateforme : même scénario en natif et en wasm (node), checksums identiques.
- Endurance : matchs entiers joués par des bots.
- Fumée web avec Playwright : la page charge, le canvas s'affiche, aucune erreur console.
- CI GitHub Actions : fmt, clippy en erreur, tests sur Linux, macOS et Windows, build web.

## 13. Choix faits par l'agent (à corriger si besoin)

- Zones de construction en bandes verticales égales, une par joueur.
- "Largués aux quatre coins de la carte" compris comme : positions aléatoires sur toute la carte, au-dessus du terrain.
- Une manche = construction puis combat ; nouvelle construction à chaque manche.
- 2 unités par joueur par défaut, 8 joueurs maximum.
- Le départ de l'hôte termine la partie en v1.
- Textes de l'interface en français.

Relief doux et débris isolés : le relief généré utilise 3 octaves de bruit, sans amplification, avec des périodes de 105 à 180 colonnes, puis la ligne de surface est lissée par une moyenne glissante de 9 colonnes ; deux colonnes voisines diffèrent d'au plus 2 cellules hors des berges de lacs, et la surface garde plus de 12 % de la hauteur d'écart sur la partie terrestre. Après chaque explosion, dans le rectangle du souffle agrandi de 2 cellules, tout amas de 4 cellules solides statiques au plus (voisinage à 4, hors liquides, poudres, fumée, particules, matériaux incassables et corps d'unités) qui ne touche aucune autre cellule solide est retiré : chaque cellule devient une particule de débris tant que la limite de particules le permet, sinon du vide.

Altitude des avions : les avions cargo (transport et ravitaillement) volent à 14 % de la hauteur de la carte, les jets de frappe 2 cellules plus bas ; les missiles d'une frappe partent du bas du jet.
