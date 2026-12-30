# Architecture

Sand Fight : artillerie 2 à 8 joueurs sur sable destructible, en natif, dans le navigateur et en pair à pair. Les valeurs chiffrées sont dans le code (`crates/sf-game/src/settings.rs`, `tuning.rs`) ; ce guide donne les mécanismes et les pièges.

## Vue d'ensemble

Une flèche va d'une crate vers celle dont elle dépend (d'après les `Cargo.toml`).

```mermaid
flowchart LR
    sim[sf-sim] --> core[sf-core] & profile[sf-profile]
    game[sf-game] --> sim & core & profile
    session[sf-session] --> game & sim & core & net[sf-net] & profile
    signal[sf-signal]
    bluetooth[sf-bluetooth] --> net
    app[sf-app] --> session & game & sim & core & profile & assets[sf-assets]
    app -->|"natif, mobile, web"| net
    app -->|"bureau et iOS"| bluetooth
    mobile[sf-mobile] -->|"Android et iOS"| app
    stress[tools/sf-stress] --> game
    xtask[tools/xtask] --> profile
    xtask -.->|"construit"| app & web[web]
    app -.->|"sandfight.wasm"| web
```

- Seuls sf-app, sf-bluetooth et les backends de sf-net touchent à la plateforme ; le reste tourne sans fenêtre ni réseau.
- Seule exception en JavaScript : `crates/sf-app/js/sf_net.js` (WebSocket, WebRTC, Web Bluetooth, `localStorage`, gestes).
- sf-profile est vide dans la version publiée ; sf-signal reproduit la signalisation publique, qui bannit vers 180 connexions en 10 min (`docs/research/webrtc.md`).
- `tools/sf-stress` joue les scénarios de charge lus par `perf check` ; `tools/xtask` porte les commandes `cargo xtask`.

## Écrans

`next_screen` (`crates/sf-app/src/screens.rs`) est la seule table de transitions de `Screen`.

```mermaid
flowchart LR
    Menu --> PlayMenu & Dev
    Dev -->|"terrain d'essai, salon simulé"| Build
    PlayMenu --> LocalSetup & OnlineMenu & Tutorial
    OnlineMenu --> HostLobby & JoinForm & NearbyList
    OnlineMenu & JoinForm & NearbyList --> ClientLobby
    LocalSetup & HostLobby & ClientLobby --> Build
    Build -->|BuildDone| Battle
    Battle <-->|"RoundOver, Continue"| RoundEnd
    Battle & RoundEnd -->|MatchOver| MatchEnd --> Menu
    Tutorial --> Mission & Lesson
    Mission <--> MissionEnd
    Lesson <--> LessonEnd
    Build & Battle & RoundEnd & Mission & Lesson --> Paused
    Paused -->|Abandon| Menu & Tutorial
```

- Hors du graphe : Settings, Skins et Failed s'ouvrent depuis plusieurs écrans ; Retour revient à l'origine ou remonte d'un niveau.
- Le terrain Généré passe aussi par Build : l'écran lance la partie au premier tick faute de zone à dessiner (`app/battle.rs`).
- Une manche suivante rentre directement en Battle ; seul un terrain Dessiné reconstruit son monde depuis le snapshot.

## Page de jeu (web)

`/play` charge le jeu dans un canvas plein fenêtre, en paysage : verrouillage de l'écran si possible, sinon scène tournée d'un quart de tour.

```mermaid
stateDiagram-v2
    [*] --> loading
    loading --> playing : postRun du module
    loading --> error : script introuvable ou abandon
    playing --> error : abandon du module
```

- La page décide seule de la taille CSS (GLFW efface celle du canvas) ; `web.rs` ne change les pixels qu'après deux images identiques.
- Chrome iOS ignore `user-scalable=no` : `blockPageGestures` annule les gestes, `lockScroll` fige `html` et `body`.
- Chrome iOS décale parfois le contenu de la marge de l'îlot après rotation : `islandGap` mesure la bande et recharge la page.
- GLFW n'écoute le relâchement que sur le canvas : `buttons.ts` envoie un `mouseup` synthétique ; `?diag` affiche un diagnostic du toucher.
- iOS n'ouvre son clavier que pour un vrai champ : sur Rejoindre, des `<input>` transparents (`text.ts`, `text_bridge.rs`) se posent sur les champs dessinés.

### Reprise après rotation

```mermaid
sequenceDiagram
    participant P as Page
    participant J as Jeu
    P->>P: bande détectée (islandGap)
    J->>P: wanted() à chaque image
    J->>P: Kept, postcard, LZ4 dans sessionStorage
    P->>P: marqueur sandfight.turned, location.reload()
    J->>J: au démarrage : lit, efface, revive()
```

- L'état porte la version du jeu et une somme de contrôle ; illisible, d'une autre version ou incohérent, il donne le menu.
- Une seule demande par rotation ; pas de rechargement sur erreur, `sessionStorage` refusé, en ligne ou terrain d'essai.
- Pendant un tir en charge le jeu ne garde rien : la demande attend la fin du tir, qui ne part jamais seul à la reprise.

### Version publiée

- `[profile.web]` compile en taille (simulation et règles en `opt-level = 3`) ; `build.rs` ajoute `-O3`, Closure et `-sENVIRONMENT=web`.
- Closure renomme les propriétés : tout nom partagé entre la page et `sf_net.js` (`web/src/app.d.ts`) doit être dans `js/externs.js`.
- `cargo xtask web --release` refuse un `sandfight.js` sans `sandfightText`, `sandfightSafeArea` ou `sandfightHardware` (`shipped.rs`).
- `sf_net.js` redéfinit `emscripten_sample_gamepad_data` : en échec, emscripten refuserait à raylib ses rappels de branchement.

## Déroulé d'une partie

`Game::step(&TickInput)` tourne à 60 ticks par seconde ; seule l'intention du joueur actif entre dans `TickInput`. `SAVE_VERSION` vaut 15.

```mermaid
stateDiagram-v2
    [*] --> Settle
    Settle --> Drop : stable ou 300 ticks
    Drop --> TurnIntro : unités au sol ou 1500 ticks
    TurnIntro --> Action : 90 ticks, 300 au plus avec ravitaillement
    Action --> Action : pilule avalée
    Action --> Retreat : tir
    Action --> Resolve : temps écoulé ou unité active morte
    Retreat --> Resolve : fin de retraite
    Resolve --> TurnIntro : stable, 30 à 360 ticks
    Resolve --> Action : pilule, retour au départ
    Resolve --> TimeChoice : pilule, seconde action finie
    TimeChoice --> TurnIntro : futur choisi
    TimeChoice --> Resolve : propriétaire parti
    Resolve --> RoundOver : un seul camp en vie
    TimeChoice --> RoundOver : un seul camp en vie
    RoundOver --> Settle : manche suivante, 240 ticks
    RoundOver --> MatchOver : manches gagnantes atteintes
```

- Ordre d'un tick : corps retirés, commandes, avions, unités, foreuse, corde, marcheurs (clones et mouton), projectiles, mines, caisses, saison, corps tamponnés, grille, phase.
- Drop : manche impaire depuis la gauche, paire depuis la droite ; en Caverne aucun avion, les unités apparaissent une à une.
- Caverne : Frappe aérienne et Bombe atomique interdites (`allows`), ni saison ni engin, caisses au sol.

## Pilule temporelle

Elle sépare le tour en deux actions jouées depuis le même instant (`time_split.rs`, `TimeStage`) ; le joueur choisit ensuite un des deux futurs.

```mermaid
stateDiagram-v2
    [*] --> First : pilule avalée
    First --> Second : résolution finie, retour au départ
    Second --> Choice : résolution finie, phase TimeChoice
    Choice --> [*] : tir après 20 ticks, ou 600 ticks
```

- `stored` est l'autre instant, compressé en LZ4 ; sa somme est dans le hachage, ses octets non.
- Chargement : taille bornée par `MAX_FROZEN` (16 Mio) avant décompression, séparation imbriquée refusée, cohérence vérifiée.
- Le départ du propriétaire ferme la séparation ; celui d'un autre est retenu dans un masque et réappliqué après chaque retour.

## Caméra

En caméra libre, la vue ne revient jamais seule ; quatre cas la reprennent (`camera_mode.rs`, `Tracking`).

```mermaid
stateDiagram-v2
    [*] --> Free
    Free --> Glide : début de tour ou recentrage (C, L3)
    Glide --> Free : arrivée ou 2,5 s
    Free --> Walk : l'unité s'éloigne de 2 cases
    Walk --> Free : déplacement manuel
    Free --> Projectile : tir en vol
    Walk --> Projectile : tir en vol
    Projectile --> Free : impact ou déplacement manuel
    Free --> Transport : avion de transport
    Transport --> Free : largage fini
```

- Hors du tour local la caméra repart de zéro ; le spectateur (`spectator.rs`, `CameraMode` Auto, Player, Free) ou le cadrage des avions prend le relais.
- En Auto, `Director` enchaîne Player, Shot et Damage (`DAMAGE_SECONDS` 1,6 s) puis revient au tireur s'il a bougé, sinon au joueur suivant.
- Zoom entier de 1x à 6x ; sur le web `sf_wheel_delta` lit le delta brut, car GLFW arrondit chaque événement à un cran.
- Accélération x1 à x4 : partie locale sans humain vivant seulement, jamais en ligne ; `TimeChoice` se joue à x1.

## Commandes tactiles

La manette à l'écran garde ses boutons ; ceux sans effet sont au repos (45 % d'opacité), captent le doigt et le transmettent.

- raylib traite tous les événements avant l'image : chaque plateforme retient les appuis (`take_touch_downs`) et `with_missed_taps` les rejoue.
- `controls.rs` retient un bouton pressé et tenu jusqu'au prochain tick simulé : un appui sur une image sans tick n'est pas perdu.
- Zones de réponse élargies autour de la croix et des boutons ; un bouton disparu absorbe les appuis 0,5 s (`PadMemory`).
- Losange comme sur une manette : Carré à gauche, Rond à droite, Triangle en haut, Croix en bas.
- Marges d'encoche : `platform::safe_insets`, bornées à 15 % ; Android par `GameActivity`, iOS par SDL, web par `env(safe-area-inset-*)`.

## États d'une unité

`Motion` (`unit.rs`) donne le mouvement ; feu, noyade, ensevelissement et mort sont des horloges et le drapeau `alive`, pas des états.

Le feu et la lave n'effacent jamais les commandes (`UnitControl.steered`) : l'unité dirigée ne saute seule qu'au contact de la lave et sans commande, les autres sautent dès qu'elles brûlent ou touchent la lave.

```mermaid
flowchart LR
    Aboard -->|largage| Parachute
    Aboard -->|"apparition en caverne"| Airborne
    Parachute -->|atterrissage| Grounded
    Grounded <-->|"saut, chute, sol"| Airborne
    Airborne -->|"mur tenu"| Climbing
    Climbing -->|"hissage, lâcher"| Grounded & Airborne
    Grounded & Airborne -->|"salto près d'un engin"| Driving
    Driving -->|"descente, expulsion, engin détruit"| Airborne
    Grounded & Airborne & Climbing & Roped -->|"tir de la foreuse"| Drilling
    Drilling -->|"second appui, fin, recul"| Airborne
    Grounded & Airborne & Climbing -->|"grappin accroché"| Roped
    Roped -->|"saut, corde rompue, recul, fin de tour"| Airborne
```

- `Aboard` et `Driving` ne sont pas exposés (`Unit::exposed`) : ni simulés ni touchés ; seul l'engin l'est.
- Une unité morte ne subit que la gravité (`step_grave`) et finit en `Grounded` sans rien écrire.
- Foreuse, grappin, clone et mouton restent exposés à l'eau, à la lave, à l'acide et au courant hors carte ; une bulle annule dégâts et recul.
- Hors carte (`SEA_MARGIN` de mer simulée) : 2 PV par 30 ticks et courant vers la zone jouable (`outside_clock`, haché).

## Projectiles, explosions et clusters

`WeaponKind` compte 36 armes, ajoutées à la fin pour ne pas casser sauvegardes et réseau ; les valeurs sont dans `weapon.rs` et `tuning.rs`.

- Lance-grenades (`Behavior::Launcher`) : un tir lâche six petites grenades dans la même image (`LAUNCHER_SALVO`, écarts d'angle et de vitesse) qui explosent au contact, sans vent ; la visée montre la trajectoire centrale.
- Poutre : le tir lance une boule (`Load::Girder`) qui vole jusqu'à la cible sans collision ni vent puis déploie la barre depuis son centre en 8 tics, autour des unités, caisses et engins présents.
- Bâtiments (`building/`, `Behavior::Build`) : la cible, à 60 cellules au plus, est le milieu du bas ; une boule (`Load::Kit`) y vole puis le bâtiment (11 x 12 pour la tourelle) apparaît et tombe d'une cellule toutes les 2 images. Une place occupée est refusée sans perdre la munition ; 8 bâtiments au plus. Il arrête balles et projectiles, subit explosions, coups et corrosion, et `resolved()` attend qu'il soit posé.
- Escalier (`building/structure.rs`, `Behavior::Stairs`) : terrain de bois seulement. La cible, à 90 cellules au plus, est le pied ; une boule (`Load::Kit`) y vole puis 12 marches de 3 x 2 se déplient en 8 images dans le sens du regard, avec un poteau toutes les 4 marches. Mêmes cellules ouvertes que la poutre ; refusé si une unité, une caisse, un véhicule ou un bâtiment est sous les marches.
- Fort (`Behavior::Fort`) : posé d'un coup autour d'une unité au sol, 27 x 22 en roche et bois, murs prolongés de 12 cellules au plus ; l'unité est portée 19 cellules plus haut. Refusé sans perte si la place d'arrivée n'est pas libre ou si l'emprise est occupée.
- Tourelle : en Action et Retreat, un ennemi visible qui bouge à 110 cellules l'alerte 30 images ; elle tire alors sur l'ennemi visible le plus proche une balle de 2 PV toutes les 5 images, jusqu'à épuiser ses 80 balles. Les positions comparées avant et après les unités et les véhicules ne sont pas sauvegardées.
- Missile de défense (`building/interceptor.rs`) : dans un rayon de 80, chaque gros projectile d'un autre camp (roquettes, grenades, bananes, frappe, napalm, bombe atomique, obus) coûte un de ses 5 missiles et reçoit `Projectile::hunted` ; 6 images plus tard il est retiré sans dégât ni trou, sauf s'il a touché avant ou si la défense est détruite. Il agit dans toutes les phases et disparaît après sa dernière interception.
- Tesla (`building/tesla.rs`) : 9 x 20, 50 points de vie, 6 tours. En Action et Retreat, toutes les 15 images, chaque unité exposée d'un autre camp à 45 cellules ou moins et pas encore frappée ce tour perd 12 points et reste électrisée 120 images (`Unit::shocked_ticks`) : ni marche, ni saut, ni visée, ni tir, charge annulée, la gravité agit toujours ; la bulle protège. Si une unité non frappée touche de l'eau, un parcours en largeur des cellules d'eau reliées à celles du rayon (6000 au plus) frappe toutes les unités au contact, camp du propriétaire compris.
- Soufflerie (`building/fan.rs`) : 12 x 14, 50 points de vie, 6 tours, sans dégât, tournée comme le tireur. La zone part de sa face, sur 70 colonnes, 10 cellules au-dessus et au-dessous de son centre, et s'arrête à la première colonne entièrement bloquée. Dans toutes les phases, `Surroundings` y ajoute 1/4 à `vel.x` de chaque projectile (sauf balles et boules de construction) et la prévision des bots passe par la même fonction ; une unité en l'air ou en parachute gagne 6/100 par image, sauf si la cellule voisine dans le sens du souffle est pleine. Les unités au sol, les caisses et les marcheurs ne bougent pas.
- Mouton explosif : un marcheur (`walker.rs`, `WalkerKind::Sheep`) qui avance, saute s'il est bloqué 12 ticks et explose sur un second appui sur Tir pendant le repli, après 600 ticks, ou au contact de l'eau profonde, de la lave ou de l'acide. Le repli dure jusqu'à 600 ticks tant que le mouton du tireur est dehors.
- Missile guidé (`projectile.rs`) : 30 ticks de vol libre, 150 ticks de guidage à vitesse constante 4 et 4 degrés par tick au plus, puis chute ; le vent n'agit qu'hors guidage.
- Armes à cible à la manette : le stick déplace le réticule, Croix pose la cible (puis charge le missile), la croix directionnelle garde marche et visée.

```mermaid
sequenceDiagram
    participant G as Game
    participant W as World
    participant C as cluster.rs
    G->>W: explode(centre, rayon)
    W-->>G: SimEvent::Explosion
    W->>C: zone rayon + 24
    C->>C: quadtree, union-find, ancrage
    alt non ancré, 12 cellules ou moins
        C->>W: retirés, débris visuels
    else non ancré, 13 à 160 cellules
        C->>W: FLAG_FALLING, tombe comme une poudre
    else plus gros ou ancré
        C->>W: reste en place
    end
    C->>W: groupes fixes de 3 cellules ou moins rendus meubles
```

- Ancrage : bord du rectangle analysé ou cellule incassable ; un corps d'unité n'est ni solide ni ancre ; voisinage à 4.
- Une cellule `FLAG_FALLING` reste meuble pour toujours : au repos elle ne réveille rien et retombe dès que son appui part.
- `UnitDamaged` et `UnitDied` portent `by` (`Unit.last_attacker`), effacé à chaque tour ; chute, lave et mer le réutilisent.

## Simulation des cellules

Cellule de 4 octets, 20 matières, chunks de 64 avec un rectangle sale courant et un pour le tick suivant.

```mermaid
stateDiagram-v2
    [*] --> Endormi
    Endormi --> Eveille : cellule modifiée dans le chunk ou un voisin
    Eveille --> Eveille : rectangle sale non vide au tick suivant
    Eveille --> Endormi : rectangle sale vide
```

- Dans un chunk éveillé : poudres, liquides, gaz, puis réactions, lignes du bas vers le haut, sens gauche-droite alterné.
- Déterminisme : aucun RNG partagé, seulement `hash32(x, y, tick ^ graine)`, entiers et virgule fixe 16.16 ; natif et wasm donnent les mêmes sommes.
- Invariant testé : réveiller tous les chunks à chaque tick donne exactement le même état.
- La silhouette des unités est tamponnée en cellules Corps avant chaque tick, retirée après ; seuls les rectangles modifiés sont téléversés.

## Avions

Un survol (`Flyover`) est un calcul entier sur le tick, à vitesse constante, sans état stocké.

```mermaid
flowchart LR
    Entree --> Croisiere -->|"20 ticks avant"| PorteOuverte -->|"au-delà de la cargaison"| Largage
    Largage -->|"cargaison suivante"| PorteOuverte
    Largage -->|"20 ticks après le dernier"| PorteFermee --> Sortie
```

- Types : Transport, Supply, Strike, Bomber, Hauler ; entrée par le bord laissant 192 cellules d'approche au moins, sinon le plus éloigné.
- Les unités naissent en `Aboard` puis passent en `Parachute` ; la phase Drop attend que toutes soient au sol.
- Un survol terminé lâche tout ce qui reste ; un avion vide finit sa route sans retenir le tour.

## Engins

Char et hélicoptère (`crates/sf-game/src/vehicle/`, trois au plus) : tamponnés dans la grille, ils arrêtent projectiles et fusil.

```mermaid
stateDiagram-v2
    [*] --> Parachute : gros porteur
    Parachute --> Grounded : sol
    Parachute --> Falling : liquide
    Grounded --> Falling : appui perdu
    Falling --> Grounded : sol
    Grounded --> Flying : hélicoptère monté
    Flying --> Landing : fin du vol
    Flying --> Falling : détruit en vol
    Landing --> Grounded : posé
```

- Monter ou descendre : salto à 10 cellules au plus d'un engin posé, avant d'avoir tiré, une fois par tour ; l'ancien pilote est expulsé.
- Engins, `boarded` et `left` sont dans la sauvegarde, la somme et `is_consistent` : la pilule temporelle les ramène au départ.
- À 0 PV le pilote est éjecté et l'engin éclate ; un hélicoptère en l'air éjecte d'abord, puis tombe avant d'éclater.

## Génération de carte

Entiers seulement (Perlin en virgule fixe, gradients de `hash32`) : identique en natif et en wasm.

```mermaid
flowchart LR
    Graine --> Biome --> Relief --> Ile --> Couches --> Cavernes --> Plan
    Plan -->|"trop de sols fermés, 4 plans au plus"| Plan
    Plan --> Structures --> Decor --> Mer --> Clusters --> Caisses
```

- Plan : salles, mines, entrées, liaisons, concrétions ; le plus ouvert des 4 tirages est gardé.
- Une option fixe un tirage sans changer l'ordre des autres : la même graine garde la même silhouette d'une option à l'autre.
- Le marcheur (`walk.rs`) rejoue la vraie physique (`unit::fly_through`) : une liaison n'est gardée que si on y entre et on en revient.
- La mer (`Canvas::with_sea`) s'ajoute après l'île et décale entrées et sites ; `prune_floating_clusters` finit la carte.

## Tutoriel

Trois missions par sujet et une leçon par élément (`crates/sf-game/src/tutorial/`) ; données dans `missions/` (un fichier par catégorie d'armes, plus `vehicles.rs`) et dans `elements.rs`.

- Sujet (`Subject`) : une arme ou un véhicule (Tank, Helicopter). Niveau (`Level`) : Facile, Moyen, Difficile, tous ouverts d'emblée. `Mission::of(sujet, niveau)` désigne la mission.
- `Course` joue la mission : `Goal` (Destroy, Reach, AtLeast, See) puis `Won` ou `Lost` ; l'élève est le joueur 0.
- Une mission fixe au besoin les munitions (sinon infinies), le vent, la durée du tour, un nombre de tours, et l'obligation de rester indemne.
- Défaites : élève mort ou blessé, instructeur perdu, munitions épuisées une fois les effets du dernier tir finis (une mine posée ou la bulle levée font patienter), véhicule détruit, tours écoulés.
- Véhicules : à pied, l'élève ne peut ni tirer ni changer d'arme ; le véhicule est le seul moyen de finir la mission.
- Progression (réglages, `tutorial`) : `levels`, liste de couples sujet et niveau terminés, et `elements`, les leçons finies. L'ancienne liste `weapons` est relue comme des niveaux Facile ; une entrée inconnue est ignorée sans perdre le reste.
- `Workshop` joue une leçon (le but doit tenir 20 pas) ; chaque mission a une solution jouée aux commandes dans les tests (`tests/suite/tutorial*.rs`).

## Bots

Ils ne produisent que des `TickInput`, avec un `Rng` à graine, et ne tournent jamais en ligne : un seul pair les calcule, le protocole ne change pas.

Les réglages et le diagramme de décision de chaque niveau sont dans `crates/sf-game/data/bots.json`. Les étapes du diagramme (`CodeStep`) sont du code ; les blocs Test et Réglage se placent entre elles.

```mermaid
stateDiagram-v2
    [*] --> Assess
    Assess --> Vehicles
    Vehicles --> Plan
    Plan --> Choose
    Choose --> Move : destination
    Choose --> Aim : tir depuis la position
    Choose --> Fire : pilule
    Choose --> Assess
    Choose --> EndTurn : aucun plan, ou mort par le feu
    Move --> Aim : destination atteinte
    Move --> Fire : engin
    Move --> Assess : replanification
    Move --> EndTurn
    Aim --> Check
    Aim --> Fire : char
    Aim --> Move : sortie d'engin
    Aim --> Assess
    Aim --> EndTurn
    Check --> Forecast
    Check --> Fire
    Check --> Aim : tir sans bruit
    Check --> Assess : tir refusé
    Check --> EndTurn
    Forecast --> Fire : tir vérifié
    Forecast --> Assess : tir refusé
    Forecast --> EndTurn
    Fire --> Check : salve
    Fire --> Move : grappin
    Fire --> Aim : après la pilule
    Fire --> Retreat
    Fire --> Assess
    Fire --> EndTurn
    Retreat --> Assess : tour suivant
    EndTurn --> Assess : tour suivant
```

- Un bloc Test lit un fait de la partie et choisit une de ses deux sorties ; un bloc Réglage multiplie un poids (état, danger, arme, caprice). Les faits sur les tirs n'existent qu'entre Plan et Choose, et les poids déjà consommés par la planification y sont refusés.
- `BotState` (Collect, Reposition, etc.) qualifie un plan, pas une étape du diagramme. Conduire un engin est `BotTask::Pilot`, la pilule `PillStep`, et `TimeChoice` a son choisisseur.
- Planificateur (`bot_planner.rs`) : chaque destination est simulée sur une copie ; `shot_is_safe` écarte les tirs contre son camp.
- Bâtiments (`bot_buildings.rs`) : depuis la position de départ seulement, tourelle si un site permis voit un ennemi à portée, tesla si un ennemi est à moins de 45 cellules d'un site et aucune de ses unités ne trempe, missile de défense sous 50 points de vie, fort sous les yeux de deux ennemis. Un plan de bâtiment est retiré dès qu'un tir vaut autant ; il n'y en a pas si le camp en a déjà un de ce type, si l'arme figure parmi les derniers tirs ou après deux tours sans résultat. Escalier et soufflerie ne sont jamais planifiés, et Faible a toute la catégorie interdite. Un tir compte en plus un tiers des dégâts faits aux bâtiments ennemis.
- Prévision (`bot_forecast.rs`) : tir et retraite joués sur une copie, par tranches ; un tir refusé est banni, 4 replanifications au plus.
- Niveaux : Moyen et Fort ne creusent pas pour se cacher quand ils sont repérés, cèdent peu au caprice et préfèrent le cocktail de lave ; Moyen décote les tirs que sa propre erreur ferait manquer ; tous deux passent leur tour quand le feu va les achever. Faible n'a rien de cela.
- Un changement de comportement écrit dans le code passe par un champ de `Tuning`, dont l'ancienne valeur est dans `crates/sf-game/tests/data/bots-reference.json` : les deux camps d'un duel partagent le même code.
- Armes à part (`bot_worms.rs`), simulées avec les fonctions du jeu : la batte cherche la lave, l'acide, l'eau ou le bas de la carte, la mitraillette tire à courte portée en vue directe en gardant la détente tenue jusqu'au chargeur vide, la poutre abrite d'un tir ou franchit un trou, le missile guidé sert surtout quand la ligne droite est coupée. Grenade bénie, banane et napalm comptent leur grand rayon, leurs morceaux et leur feu.
- Mouton : envisagé depuis la position de départ seulement (son parcours coûte cher) ; l'instant de l'explosion est choisi au lâcher, puis FEU est pressé une seule fois dès qu'aucune unité amie n'est à portée.
- Engin ou tir : face à un engin, un tir d'une arme à munitions limitées perd `SCARCE_AMMO_VALUE` divisé par le stock restant ; arme illimitée et tir qui élimine ne perdent rien.
- En Faible : ni mine, téléporteur, foreuse, grappin, pilule, bulle, poutre, mouton ni missile guidé, hors cas de secours.
- Limites : mine, mur de roche et poing sont rarement choisis ; en Faible sans mort subite, deux unités séparées par un liquide peuvent ne jamais conclure.

## Réseau et session

Lockstep déterministe en étoile autour de l'hôte : la partie est un journal de battements que chaque machine rejoue, écrit par un seul joueur à la fois. La grille n'est jamais envoyée en jeu.

```mermaid
sequenceDiagram
    participant C as Client
    participant S as Signalisation PeerJS
    participant H as Hôte
    H->>S: enregistrement sandfight-v1-CODE
    C->>S: OFFER
    S->>H: OFFER
    H->>S: ANSWER
    S->>C: ANSWER
    C->>H: Hello (version, nom, apparence)
    H->>C: Welcome ou Reject, LobbyState, MatchStart
    loop toutes les 45 ms
        C->>H: Report (accusé, battements, votes, sceaux)
        H->>C: Report
    end
    H->>C: Resync si écart
```

- `PROTOCOL_VERSION` vaut 19 (premier champ de `Hello`), refusée si différente ; une nouvelle variante de `Message` s'ajoute à la fin.
- Signalisation `sf-signal` : `--max-per-address` borne les connexions par adresse (64 par défaut, 0 pour désactiver, nécessaire derrière un proxy inverse qui masque les adresses).
- Deux canaux : fiable (id 0, fragments de 16 000 octets, LZ4) pour salon et réparations ; rapide (id 1, sans ordre) pour le journal.
- L'hôte reprend l'écriture si celui qui écrit est muet 2 s ou en retard de 900 ticks, et ne la rend pas avant 10 s ; un client sans nouvelle de l'hôte 15 s quitte.
- Pair muet 900 ms : un seul petit message toutes les 150 ms, car SCTP réduit la fenêtre à un paquet et bloquerait la reprise jusqu'à 15 s.
- Réparation : somme toutes les 60 ticks ; somme fausse, conflit ou retard au-delà du journal gardé donnent un `Resync`, un par seconde et par joueur.

### Réseau d'essai

- `LinkProfile` (`crates/sf-net/src/conditions.rs`) décrit latence, gigue, pertes par rafales, désordre, doublons et débit ; tirage par graine, rejouable.
- Réseau en mémoire (`memory.rs`, `sctp.rs`) : temps virtuel et modèle de SCTP ; une perte retient la voie fiable, la voie rapide partage sa fenêtre.
- Relais UDP (`rtc/relay.rs`, feature `relay`) : vraies piles WebRTC sur la boucle locale, pour vérifier le modèle ; `cargo xtask net-stress [--real]` joue huit profils (`local`, `bon`, `moyen`, `mauvais`, `un-lent`, `rafales`, `coupure`, `arrivee` : `crates/sf-session/src/stress.rs`).

### Confiance et triche

L'hôte est le seul relais : un joueur modifié peut noyer ou mal former, un hôte modifié peut aussi inventer des coups ou dire deux choses différentes. Trois couches répondent : bornes, garde de débit, confiance signée (`identity.rs`, `chain.rs`, `journal.rs`, `council.rs`, `guard.rs`).

- Bornes : réglages, salon, départ, carte compressée et `Resync` sont refusés hors limites ; `decompress_within` refuse la taille annoncée avant d'allouer.
- Garde de l'hôte, un par pair, avant décodage : 600 messages puis 150 par seconde, 4 Mo puis 512 Ko par seconde, discussion 5 puis 1 par seconde. Fautes en points (mal formé 10, inattendu 5, débit 1, faux 50), 2 oubliés par seconde, exclusion à 100 ; un pair sans `Hello` valable est coupé après 10 s.
- Garde du client sur l'hôte : seaux quatre fois plus grands, discussion de sept joueurs relayés (35 puis 7 par seconde). Une absence (onglet en arrière-plan) est créditée.
- Identité : une clé ed25519 tirée pour chaque session ; un `Hello` dont la clé est prise ou invalide est refusé, et sans aléa du système la partie en ligne échoue.
- Sceau : l'auteur de battements signe l'empreinte enchaînée du journal jusqu'au dernier. L'hôte n'écrit rien sans ce sceau, un client ne joue que ce qui est prouvé. Sceau faux, ou rien de prouvé pendant 300 ticks : la partie du client s'arrête.
- Vote : chaque pair signe la somme de l'état toutes les 60 ticks, à une position du journal, avec l'écho du dernier vote de l'hôte. Deux sommes de l'hôte pour une position, une majorité des présents contre lui ou un troisième désaccord arrêtent la partie ; un désaccord isolé se répare par `Resync`.
- Code de table : six caractères tirés des réglages, de la graine, de la carte et des clés, affichés au menu de pause. Des joueurs qui lisent des codes différents ne sont pas à la même table.

Ce qui n'est pas couvert :

- l'hôte choisit la graine et connaît donc le vent à venir ;
- l'hôte peut retenir des messages, des votes ou exclure un joueur ; s'il n'envoie plus que des signes de vie vides, la partie du client se fige sans alerte ;
- les clés ne prouvent pas qui est derrière : l'hôte peut occuper des sièges avec les siennes, qui pèsent dans la majorité, et seule la comparaison des codes révèle un échange de clés ;
- à deux joueurs il n'y a pas de majorité : un désaccord répété arrête la partie sans désigner de coupable ;
- un joueur parti pendant la construction reste compté parmi les présents, la majorité est plus dure à atteindre ;
- un robot de visée reste indétectable, il n'envoie que des commandes permises.

## Jeu à proximité (Bluetooth)

Sans accès en ligne, "En ligne" passe par le BLE : `NearbyTransport` (`crates/sf-net/src/nearby/`) implémente le même trait `Transport` ; ni code, ni lien, ni serveur.

```mermaid
flowchart LR
    Sondes -->|"serveur joignable ou inconnu"| Internet
    Sondes -->|"injoignable, Bluetooth présent"| Bluetooth
    Sondes -->|"injoignable, Bluetooth absent"| Rien["En ligne masqué"]
```

- L'hôte est périphérique GATT (UUID `5af1dNNN-7c2e-4b6a-9d3e-2f0c8a51b601`), l'invité central ; 4 joueurs au plus (`MAX_NEARBY_PLAYERS`).
- La radio perd et désordonne : trames `Knock`, `Open`, `Data`, `Ack`, `Fast` ; la taille se négocie en descendant jusqu'à 20 octets.
- Liaison non chiffrée : tout appareil à portée peut lire la carte ou prendre une place. Radios réelles non essayées entre deux appareils.

## Rendu

```mermaid
flowchart LR
    Ciel["Ciel, îles, mer"] --> Nuages["Nuages, météo"] --> Monde["Texture du monde"] --> Decor["Décor riche"] --> Scene["Unités, projectiles, effets"] --> HUD["HUD, tactile"] --> Voile
```

- Un trait passe par `draw_segment` (`gfx.rs`) pour rester dans un seul lot ; un mélange additif ne s'ouvre que pour une lumière.
- Ombre des grottes (`shade.rs`, `ShadeField`) : opacité en `SHADE_LEVELS` paliers selon la distance au ciel ouvert, un mur plein arrête la propagation.
- Un changement repeint son rectangle élargi de `SHADE_FADE` (`with_shade_reach`) ; le résultat égale un repeint complet (`partial_repaints_match_a_full_paint`).
- Web et mobile : `sharp_shader.rs` remplace le shader `mediump` de raylib par un `highp` (texel exact) ; finir un mode shader par `apply()`.
- Nuages fendus (`cloud.rs`) : les sillages des tirs et des avions changent un nuage en cellules d'un pixel (`Split`) poussées de part et d'autre, qui se referment puis redeviennent un sprite ; purement visuel.
- Feuillage (`foliage.rs`) : les suites de cellules `Leaves` sont redessinées décalées d'une cellule selon le vent et perdent des feuilles selon la saison ; la simulation n'en lit rien.

## Langues

`sf-lang` porte la langue courante (une par fil, français au départ) et un catalogue par langue ; la clé est le texte français du code.

- Format de `crates/sf-lang/data/<code>.lang` : blocs de deux lignes, la clé puis la traduction, séparés par une ligne vide ; les repères `{0}`, `{1}` et `{rival}` restent, dans l'ordre voulu.
- `tr` rend la clé si la traduction manque ; `install` refuse un fichier incomplet, à clé en double ou aux repères `{0}` différents.
- Réglage "Langue" (`language.rs`) : "auto" (Système) ou un code, enregistré sous `language` ; seules les langues `Lang::drawable` sont proposées, un code inconnu se lit "auto". Le changement s'applique sans redémarrer, sur le fil de l'interface.
- Natif : les fichiers sont embarqués dans le binaire. "auto" suit `platform::system_languages` ; une langue inconnue ou non affichable donne l'anglais.
- Web : rien n'est embarqué ; `cargo xtask web` et `site` copient les fichiers dans `game/lang/`, mis en cache par le service worker.
- Ordre de choix sur le web (`web/src/lib/play/language.ts`) : réglage du jeu s'il n'est pas "auto", sinon `localStorage["sandfight-language"]`, sinon la langue de l'adresse (`/ru/play` ; `/play` ne compte pas), sinon `navigator.languages` ; une langue non affichable donne l'anglais.
- La page pose `window.sandfightLanguage = { code, system, text }` ; le jeu la lit à chaque image (`sf_language_take`) et n'installe une langue qu'une fois par exécution. `system` est le choix "auto" de la page, affiché dans le réglage.
- La page lance le jeu au bout de 3 s au plus : un fichier en retard est installé à son arrivée, un fichier introuvable laisse le français.
- Au changement de réglage, le jeu demande le fichier par `sf_language_request` ; seule la réponse à la dernière demande est posée.
- Ajouter une langue : écrire son fichier avec les mêmes clés que `en.lang`, l'ajouter à `embedded` (`catalog.rs`), et pour une langue neuve à `Lang` et `languages.txt`.
- La police ne couvre que le latin et le cyrillique : une autre écriture reste hors de `Lang::drawable`.
- Contrôles : `every_catalog_has_the_same_keys`, `every_translation_can_be_drawn` et les audits de largeur de `fit_audit.rs`, joués pour chaque langue affichable.

## Thèmes du jour

Un `Theme` (`calendar.rs`) est une saison ou une fête ; en partie la saison vient de la partie, la fête du calendrier. `?theme=<nom>` ou l'argument de ligne de commande le force.

- Saisons de partie (`season.rs`) : terrain Généré seulement, une saison tous les 3 tours ; effets tirés par `hash32(tick, colonne)`.
- `web/src/lib/season.ts` et le script de `app.html` reprennent `calendar.rs` (test d'équivalence) ; `credits.ts` liste les dépendances.

### Accueil vivant

Le fond du menu est une carte générée Petite peuplée d'habitants immortels (`home/cycle.rs`, `HomePhase`).

```mermaid
flowchart LR
    Calm -->|10 s| Alert -->|2 s| Raid -->|16 s| Lull -->|3 s| Rebuild -->|"carte rebâtie ou 16 s"| Party -->|3 s| Calm
```

- Raid : 2 ou 3 avions, 5 à 7 missiles chacun ; Rebuild : murs de roche jusqu'à retrouver la copie de la carte.

## Mode dev

Le menu Développement (build debug natif) ouvre éditeurs de sprites, de sons et de chat, terrain d'essai, salon simulé (`dev/room.rs`) et la page Intelligence des bots.

- Intelligence des bots (`dev/brain_*.rs`) : un onglet par niveau, le diagramme éditable et les réglages ; "Enregistrer" réécrit `bots.json`, lu à la compilation par `Brains::shipped`.
- Essayer : une partie de quatre bots avec le cerveau affiché, dont le chemin suivi et les faits lus (la trace, `Bot::path`) sont montrés sur le diagramme.
- Duel : 100 parties du cerveau modifié contre le cerveau enregistré, et un verdict. En ligne de commande : `sf-stress duel`.
- Chaque branche est gardée par `DEV_TOOLS`, faux en release ; `web --release`, `site --release`, `package` et mobile échouent s'il en reste (`shipped.rs`).
- Hors `dev/`, réglages, lien profond et banc, `sf-app` ne lit aucune donnée à l'exécution (voir `docs/ASSETS.md`).

## Tests et vérification continue

`cargo xtask test` et `ci` ne refont que ce qu'une modification peut toucher ; le résident le fait dès l'enregistrement.

```mermaid
stateDiagram-v2
    [*] --> Repos : première commande test ou ci
    Repos --> Attente : fichier modifié
    Attente --> Travail : 300 ms de calme, ou commande en attente
    Travail --> Attente : fichier modifié, processus tués
    Travail --> Repos : verdict écrit
    Repos --> [*] : 30 min sans activité, xtask modifié ou resident stop
```

- Un seul binaire d'intégration par crate (`tests/suite/main.rs`) ; `crates/sf-app/src/suite/` pour sf-app.
- Clé d'un test : empreinte de tout ce qu'il peut atteindre, lue dans les objets de rustc (`suite/objects.rs`, `graph.rs`), sans numéros de ligne.
- Un succès est rangé dans `target/xtask/proven.bin` du dépôt principal, commun aux espaces de travail ; un échec n'est jamais gardé.
- Lecture incomplète (format non ELF, objet illisible) : la clé couvre le binaire entier. La sélection est prouvée par mutation.

## Profilage

`sf-profile` enregistre où passe le temps dans les builds de débogage et avec la feature `profile` ; sinon `ENABLED` est faux et les appels sont vides.

- Quatre mesures : portée, intervalle, compteur, marque ; les noms sont fermés dans `catalogue.rs`, une mesure neuve s'y ajoute d'abord.
- `cargo xtask profile record` joue une partie de bots (`tools/sf-stress`, scénarios de `sf_game::stress`, dont `tout` pose aussi les quatre bâtiments actifs) ; la même graine rejoue la même partie.
- Lecture : `report`, `frame`, `diff` (échoue si un poste ralentit de plus de 10 %), `view` (page HTML), `export` (Perfetto) ; F9 écrit la boîte noire.

## Applications mobiles

Les deux applications exécutent `sf_app::run` via `sf-mobile` ; ce qui dépend du système est dans `crates/sf-app/src/platform/` (règles pures testées sur l'hôte).

- iOS : sans projet Xcode ; `xtask` télécharge SDL3 (version et SHA-256 fixés), compile les sources C de raylib avec `xcrun clang` et assemble l'ipa.
- En arrière-plan la boucle et le son s'arrêtent : l'hôte suspend la partie pour tous, un invité qui n'entend plus l'hôte 15 s quitte.
- Android coupe la boucle à la perte du focus, le son à la pause ; iOS ignore une simple inactivité (centre de contrôle).
- Limites : raylib ne recrée pas le contexte GL perdu sur Android ; iOS non signé ; aucun essai sur appareil réel.
