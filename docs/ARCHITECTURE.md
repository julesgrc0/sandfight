# Architecture
Sand Fight : artillerie 2 à 8 joueurs sur sable destructible, en natif, dans le navigateur et en pair à pair. Les valeurs sont dans `crates/sf-game/src/settings.rs` et `tuning.rs`.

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
    xtask -.->|construit| app & web
    app -.->|sandfight.wasm| web
```
- Seuls sf-app, sf-bluetooth et les backends de sf-net touchent à la plateforme ; le reste tourne sans fenêtre ni réseau.
- Seule exception en JavaScript : `crates/sf-app/js/sf_net.js` (WebSocket, WebRTC, Web Bluetooth, `localStorage`, gestes).
- sf-profile est vide dans la version publiée. `tools/sf-stress` joue les scénarios lus par `perf check`.
- sf-signal reproduit la signalisation publique, qui bannit vers 180 connexions en 10 min (`docs/research/webrtc.md`).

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
- La page du tutoriel défile (`page_scroll.rs` : molette, doigt, souris, barre, focus) ; `app/tutorial_page.rs` la dessine.

## Page de jeu (web)
`/play` charge le jeu dans un canvas plein fenêtre, en paysage : verrouillage de l'écran si possible, sinon scène tournée d'un quart de tour.
```mermaid
stateDiagram-v2
    [*] --> loading
    loading --> playing : postRun du module
    loading --> error : script introuvable ou abandon
    playing --> error : abandon ou WebAssembly.RuntimeError
```
| Sujet | Règle |
| --- | --- |
| Taille | la page décide seule de la taille CSS ; `web.rs` ne change les pixels qu'après deux images identiques |
| Chrome iOS | `blockPageGestures` annule le zoom, `lockScroll` fige la page, `islandGap` recharge après une rotation décalée |
| Toucher | `buttons.ts` envoie un `mouseup` synthétique ; `?diag` affiche un diagnostic |
| Clavier iOS | des `<input>` transparents (`text.ts`, `text_bridge.rs`) se posent sur les champs dessinés |
| Plantage | pas de message de panique : la page affiche "Le jeu s'est arrêté" (`crash.ts`) |

### Reprise après rotation
La page se recharge sans perdre la partie.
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
- Une demande par rotation ; pas de rechargement sur erreur, `sessionStorage` refusé, en ligne ou terrain d'essai.
- Pendant un tir en charge le jeu ne garde rien : la demande attend la fin du tir, qui ne part jamais seul à la reprise.

### Version publiée
Le profil `web` vise la taille ; `cargo xtask web --release` contrôle la sortie.
- La std est recompilée en version compacte (`build-std`, `optimize_for_size`, `panic=immediate-abort`) : `rust-src` requis.
- `[profile.web]` compile en `z` ; simulation et maths restent en 3, les fonctions chaudes de mapgen sont en `inline(always)`.
- Closure renomme les propriétés : tout nom partagé entre la page et `sf_net.js` doit être dans `js/externs.js`.
- `shipped.rs` refuse un `sandfight.js` sans `sandfightText`, `sandfightSafeArea` ou `sandfightHardware`, et tout outil de dev.
- `sf_net.js` redéfinit `emscripten_sample_gamepad_data` : en échec, emscripten refuserait à raylib ses rappels de branchement.

## Déroulé d'une partie
`Game::step(&TickInput)` tourne à 60 ticks par seconde ; seule l'intention du joueur actif entre dans `TickInput`.
```mermaid
stateDiagram-v2
    [*] --> Settle
    Settle --> Drop : stable ou 300 ticks
    Drop --> TurnIntro : unités au sol ou 1500 ticks
    TurnIntro --> Action : 90 ticks, 420 au plus avec ravitaillement
    Action --> Action : pilule avalée
    Action --> Retreat : tir
    Action --> Resolve : temps écoulé ou unité active morte
    Retreat --> Resolve : fin de retraite
    Resolve --> TurnIntro : stable, 30 à 420 ticks
    Resolve --> Action : pilule, retour au départ
    Resolve --> TimeChoice : pilule, seconde action finie
    TimeChoice --> TurnIntro : futur choisi
    TimeChoice --> Resolve : propriétaire parti
    Resolve --> RoundOver : un seul camp en vie
    TimeChoice --> RoundOver : un seul camp en vie
    RoundOver --> Settle : manche suivante, 240 ticks
    RoundOver --> MatchOver : manches gagnantes atteintes
```
- Tick : avions, unités, véhicules, perceuse, cordes, marcheurs, projectiles, bâtiments, mines, caisses, saison, puis le monde.
- La sauvegarde (`SAVE_VERSION` 16, `save.rs`) est validée au chargement (`*_consistent`) : le jeu en ligne l'envoie.
- Drop : manche impaire depuis la gauche, paire depuis la droite ; en Caverne aucun avion, les unités apparaissent une à une.
- Caverne : frappe aérienne, napalm et bombe atomique interdits (`allows`), ni saison ni véhicule.

## Pilule temporelle
Elle sépare le tour en deux actions jouées depuis le même instant (`time_split.rs`, `TimeStage`) ; le joueur choisit ensuite un futur.
```mermaid
stateDiagram-v2
    [*] --> First : pilule avalée
    First --> Second : résolution finie, retour au départ
    Second --> Choice : résolution finie, phase TimeChoice
    Choice --> [*] : tir après 20 ticks, ou 600 ticks
```
- `stored` est l'autre instant, compressé en LZ4 ; sa somme est dans le hachage, ses octets non.
- Chargement : taille bornée par `MAX_FROZEN` avant décompression, séparation imbriquée refusée, cohérence vérifiée.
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
- Hors du tour local la caméra repart de zéro ; le spectateur (`spectator.rs`, Auto, Player, Free) ou le cadrage des avions prend le relais.
- En Auto, `Director` enchaîne Player, Shot et Damage (`DAMAGE_SECONDS`) puis revient au tireur s'il a bougé, sinon au joueur suivant.
- Zoom entier de 1x à 6x ; sur le web `sf_wheel_delta` lit le delta brut, car GLFW arrondit chaque événement à un cran.
- Accélération x1 à x4 : partie locale sans humain vivant seulement, jamais en ligne ; `TimeChoice` se joue à x1.

## Commandes tactiles
La manette à l'écran garde ses boutons ; ceux sans effet sont grisés, captent le doigt et le transmettent.
| Sujet | Règle |
| --- | --- |
| Appuis rapides | chaque plateforme retient les appuis (`take_touch_downs`), `with_missed_taps` les rejoue |
| Image sans tick | `controls.rs` retient un bouton pressé jusqu'au prochain tick simulé |
| Zones | élargies autour de la croix et des boutons ; un bouton disparu absorbe les appuis (`PadMemory`) |
| Disposition | losange de manette : Carré à gauche, Rond à droite, Triangle en haut, Croix en bas |
| Encoches | `platform::safe_insets` : Android par `GameActivity`, iOS par SDL, web par `env(safe-area-inset-*)` |

## États d'une unité
`Motion` (`unit.rs`) donne le mouvement ; feu, noyade, ensevelissement et mort sont des horloges et le drapeau `alive`.
```mermaid
flowchart LR
    Aboard -->|largage| Parachute
    Aboard -->|"apparition en caverne"| Airborne
    Parachute -->|atterrissage| Grounded
    Grounded <-->|"saut, chute, sol"| Airborne
    Airborne -->|"mur tenu"| Climbing
    Climbing -->|"hissage, lâcher"| Grounded & Airborne
    Grounded & Airborne -->|"salto près d'un véhicule"| Driving
    Driving -->|"descente, expulsion, véhicule détruit"| Airborne
    Grounded & Airborne & Climbing & Roped -->|"tir de la perceuse"| Drilling
    Drilling -->|"tir relâché, fin, recul"| Airborne
    Grounded & Airborne & Climbing -->|"grappin accroché"| Roped
    Roped -->|"saut, corde rompue, recul, fin de tour"| Airborne
```
- `Aboard` et `Driving` ne sont pas exposés (`Unit::exposed`) : ni simulés ni touchés ; seul le véhicule l'est.
- Feu et lave n'effacent jamais les commandes (`UnitControl.steered`) ; les unités non dirigées sautent quand elles brûlent.
- Une unité morte ne subit que la gravité (`step_grave`) et finit en `Grounded` sans rien écrire.
- Hors carte (`SEA_MARGIN`) : dégâts réguliers et courant vers la zone jouable (`outside_clock`, haché).

## Armes
`WeaponKind` compte 36 armes, ajoutées à la fin pour ne pas casser sauvegardes et réseau (`weapon.rs`, valeurs dans `tuning.rs`).
| Comportement (`Behavior`) | Règle | Fichier |
| --- | --- | --- |
| Explosive, Bouncing, Payload | projectile chargé ; impact, mèche ou dépôt d'une matière | `game.rs`, `projectile.rs` |
| Launcher | six petites grenades dans la même image, sans vent | `game.rs` (`launcher_salvo`) |
| Homing | vol libre puis guidage à vitesse constante, puis chute ; vent hors guidage seulement | `projectile.rs` |
| Hitscan, Burst, Beam | balle ; rafale tant que le tir est tenu ; rayon à longue portée | `game.rs` |
| Melee, Bat, Placed, Mine | coup, batte, dynamite posée, mine à déclenchement | `game.rs`, `objects.rs` |
| Airstrike, Napalm, Atomic | un avion lâche la charge sur la cible | `flyover.rs` |
| Wall, Girder | mur de roche ; poutre qui vole puis se déplie autour des unités | `game.rs` |
| Build, Stairs, Fort | bâtiment, escalier de bois, fort autour d'une unité | `building/` |
| Drill | creuse tant que le tir est tenu | `drill.rs` |
| Grapple | corde accrochée au décor | `rope.rs` |
| Teleport, Shield, TimePill | déplacement à la cible, bulle contre dégâts et recul, pilule | `game.rs`, `shield.rs`, `time_split.rs` |
| Sheep, Clone | marcheurs ; le mouton explose sur un second tir, à la fin ou dans un liquide | `walker.rs` |
- Armes à cible à la manette : le stick déplace le réticule, Croix pose la cible ; la croix directionnelle garde marche et visée.

### Perceuse
Le tir ouvre un forage qui ne dure que tant que la détente est tenue (`drill.rs`).
```mermaid
stateDiagram-v2
    [*] --> Creuse : tir avec la Perceuse
    Creuse --> Repos : tir relâché
    Repos --> Creuse : tir repris
    Repos --> [*] : 180 ticks sans tir
    Creuse --> Chute : ni appui ni matière devant
    Chute --> Creuse : appui retrouvé
    Creuse --> [*] : temps écoulé, explosion, mort ou décharge
```
- La perceuse s'arrête après 180 images relâchée sans creuser, et tombe quand elle n'a plus d'appui ni de matière à mordre.
- Elle dure la moitié du temps restant, avec un minimum ; la roche-mère ne se creuse pas.

## Bâtiments
`Behavior::Build` : une boule vole jusqu'au pied choisi, le bâtiment apparaît et tombe jusqu'à un appui (`building/`, 8 au plus).
| Bâtiment | Portée d'action | Rythme | Fin de vie |
| --- | --- | --- | --- |
| Tourelle | ennemi visible à 110 | vise 42 ticks, une balle tous les 36 | 20 balles |
| Missile de défense | 80 | un missile par gros projectile ennemi, 30 ticks de poursuite | 5 missiles |
| Tesla | 45, et l'eau reliée | examen tous les 8 ticks, charge 48, repos 30 | 6 tours |
| Soufflerie | 70 colonnes devant sa face | continu, pousse projectiles et unités en l'air | 6 tours |
- Placement refusé sans perdre la munition si la place est prise ; il arrête balles et projectiles, et subit explosions, coups et corrosion.
- Missile de défense : la cible poursuivie (`Projectile::hunted`) file au quart de sa vitesse, sans gravité, vent ni guidage.
- Soufflerie : `gust_at` sert aussi à la prévision des bots ; ni les unités au sol, ni les caisses, ni les marcheurs ne bougent.
- Escalier et fort sont du décor posé (`structure.rs`), pas des bâtiments ; le fort porte l'unité en hauteur.
- Affichage à part (`building_fx.rs`) : canon, réticule, balles, arcs, missile en courbe.

### Tourelle
La tourelle ne s'alerte que d'un ennemi visible qui bouge, en Action et Retreat.
```mermaid
stateDiagram-v2
    [*] --> Repos
    Repos --> Vise : ennemi visible qui bouge
    Vise --> Rafale : visée complète
    Rafale --> Rafale : balle suivante
    Rafale --> Vise : cible perdue
    Vise --> Repos : alerte éteinte ou fin du combat
    Rafale --> Repos : alerte éteinte ou plus de balles
```
- La visée se perd plus vite qu'elle ne se gagne ; les dégâts tombent à l'arrivée de la balle, pas au tir.

### Tesla
La charge se voit : sortir du rayon avant la fin évite la décharge.
```mermaid
stateDiagram-v2
    [*] --> Repos
    Repos --> Charge : ennemi à portée ou dans l'eau reliée
    Charge --> Frappe : 48 ticks
    Charge --> Repos : plus personne
    Frappe --> Repos : repos 30 ticks
```
- Une unité n'est frappée qu'une fois par tour ; électrisée, elle ne marche, ne saute, ne vise ni ne tire ; la bulle protège.
- La décharge dans l'eau suit les cellules reliées au rayon et touche aussi le camp du propriétaire.

## Explosions et amas
Une explosion rend meubles ou retire les morceaux de terrain qu'elle détache (`cluster.rs`).
```mermaid
sequenceDiagram
    participant G as Game
    participant W as World
    participant C as cluster.rs
    G->>W: explode(centre, rayon)
    W-->>G: SimEvent::Explosion
    W->>C: zone rayon + 24
    C->>C: quadtree, union-find, ancrage
    alt non ancré, petit
        C->>W: retirés, débris visuels
    else non ancré, moyen
        C->>W: FLAG_FALLING, tombe comme une poudre
    else gros ou ancré
        C->>W: reste en place
    end
    C->>W: groupes fixes minuscules rendus meubles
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
- Dans un chunk éveillé : poudres, liquides, gaz, puis réactions, du bas vers le haut, sens gauche-droite alterné.
- Déterminisme : aucun RNG partagé, seulement `hash32(x, y, tick ^ graine)` et la virgule fixe ; natif et wasm donnent les mêmes sommes.
- Invariant testé : réveiller tous les chunks à chaque tick donne exactement le même état.
- La silhouette des unités est tamponnée en cellules Corps avant chaque tick, retirée après ; seuls les rectangles modifiés sont téléversés.

## Avions
Un survol (`Flyover`) est un calcul entier sur le tick, sans état de mouvement stocké : il freine avant de larguer.
```mermaid
flowchart LR
    Entree --> Croisiere -->|freinage| Lent -->|"avant chaque charge"| PorteOuverte --> Largage
    Largage -->|"charge suivante"| PorteOuverte
    Largage -->|"après la dernière"| PorteFermee -->|reprise| Sortie
```
- Types : Transport, Supply, Strike, Bomber, Hauler ; les vitesses de croisière et de largage sont dans `FlyoverKind::pace`.
- Entrée par le bord qui laisse assez d'approche, sinon le plus éloigné.
- Les unités naissent en `Aboard` puis passent en `Parachute` ; la phase Drop attend que toutes soient au sol.
- Un survol terminé lâche tout ce qui reste ; un avion vide finit sa route sans retenir le tour.

## Véhicules
Char, hélicoptère et foreuse (`vehicle/`, trois au plus) sont tamponnés dans la grille : ils arrêtent projectiles et fusil.
```mermaid
stateDiagram-v2
    [*] --> Parachute : gros porteur
    Parachute --> Grounded : sol
    Parachute --> Falling : liquide
    Grounded --> Falling : appui perdu
    Falling --> Grounded : sol
    Grounded --> Flying : hélicoptère monté
    Flying --> Landing : retour, fin du vol ou salto
    Flying --> Falling : détruit en vol
    Landing --> Grounded : posé
    Grounded --> Epave : PV à zéro
    Falling --> Epave : PV à zéro, arrivé au sol
    Epave --> [*] : explosion
```
- Monter ou descendre : salto près d'un véhicule posé, avant d'avoir tiré, une fois par tour ; l'ancien pilote est expulsé.
- Foreuse : tir tenu, elle avance, creuse et mord ce qui est devant (`borer.rs`) ; les bots ne la montent pas.
- Char : il renverse arbres et murs fins (`topple.rs`) et écrase les unités ; il pose à plat ou penché à l'écran (`vehicle_rest.rs`).
- Véhicules, `boarded` et `left` sont dans la sauvegarde et la somme : la pilule temporelle les ramène au départ.

## Génération de carte
Entiers seulement (Perlin en virgule fixe, gradients de `hash32`) : identique en natif et en wasm.
```mermaid
flowchart LR
    Graine --> Biome --> Relief --> Ile --> Couches --> Cavernes --> Plan
    Plan -->|"trop de sols fermés, 4 plans au plus"| Plan
    Plan --> Structures --> Decor --> Mer --> Clusters --> Caisses
```
- Plan : salles, mines, entrées, liaisons, concrétions ; le plus ouvert des 4 tirages est gardé.
- Une option fixe un tirage sans changer l'ordre des autres : la même graine garde la même silhouette.
- Le marcheur (`walk.rs`) rejoue la vraie physique (`unit::fly_through`) : une liaison n'est gardée que si on y entre et on en revient.
- La mer (`Canvas::with_sea`) s'ajoute après l'île et décale entrées et sites ; `prune_floating_clusters` finit la carte.

## Tutoriel
Trois missions par sujet (arme ou véhicule) et une leçon par élément (`tutorial/` : `missions/`, `elements.rs`).
```mermaid
stateDiagram-v2
    [*] --> Ouvert : niveau Facile
    [*] --> Ferme : Moyen et Difficile
    Ferme --> Ouvert : niveau précédent réussi
    Ouvert --> Reussi : mission gagnée, 1 à 3 étoiles
    Reussi --> Reussi : meilleur score gardé
```
- Étoiles : chaque mission a un `Par` en tirs ou en secondes (`stars.rs`) ; une seule étoile ouvre le niveau suivant.
- `Course` joue la mission : `Goal` (Destroy, Reach, AtLeast, See) puis `Won` ou `Lost` ; `Workshop` joue une leçon.
- Une mission fixe au besoin munitions, vent, durée, nombre de tours ; à véhicule, on ne tire qu'à bord.
- Progression (réglages) : `stars` et `elements` ; les anciennes listes `weapons` et `levels` valent une étoile.
- Chaque mission a une solution jouée aux commandes dans les tests (`tests/suite/tutorial*.rs`).

## Bots
Ils ne produisent que des `TickInput`, avec un `Rng` à graine, et ne tournent jamais en ligne.
```mermaid
flowchart LR
    Assess --> Vehicles --> Plan --> Choose
    Choose --> Move & Aim & Fire & Assess & EndTurn
    Move --> Aim & Fire & Assess & EndTurn
    Aim --> Check & Fire & Move & Assess & EndTurn
    Check --> Forecast & Fire & Aim & Assess & EndTurn
    Forecast --> Fire & Assess & EndTurn
    Fire --> Check & Move & Aim & Retreat & Assess & EndTurn
    Retreat & EndTurn --> Assess
```
| Sujet | Règle |
| --- | --- |
| Réglages | `data/bots.json`, compilé aussi en `bots.bin` par `cargo run -p sf-game --example pack_brains` ; un essai refuse un fichier périmé |
| Blocs | `CodeStep` est du code ; les blocs Test (fait de la partie) et Réglage (poids) se placent entre les étapes |
| Plans | chaque destination est simulée sur une copie ; `shot_is_safe` écarte les tirs contre son camp (`bot_planner.rs`) |
| Prévision | tir et retraite joués sur une copie (`bot_forecast.rs`), un tir refusé est banni |
| Comportement | un changement passe par un champ de `Tuning`, l'ancienne valeur dans `tests/data/bots-reference.json` |
- Bâtiments (`bot_buildings.rs`) : tourelle, tesla, défense et fort ; jamais escalier ni soufflerie, et aucun en Faible.
- Armes à part (`bot_worms.rs`) : batte, mitraillette, poutre et missile guidé, simulées avec les fonctions du jeu.
- Faible n'utilise ni mine, téléporteur, perceuse, grappin, pilule, bulle, poutre, mouton ni missile guidé, hors secours.
- Limites : mine, mur de roche et poing sont rarement choisis ; en Faible sans mort subite, deux camps séparés peuvent ne pas conclure.

## Réseau et session
Lockstep en étoile autour de l'hôte : la partie est un journal de battements rejoué par chacun ; la grille n'est jamais envoyée en jeu.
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
| Sujet | Règle |
| --- | --- |
| Version | `PROTOCOL_VERSION` 19 dans `Hello`, refusée si différente ; une variante de `Message` s'ajoute à la fin |
| Canaux | fiable (fragments, LZ4) pour salon et réparations ; rapide, sans ordre, pour le journal |
| Relais de l'écriture | muet 2 s ou retard de 900 ticks : l'hôte écrit, 10 s au moins ; client sans hôte 15 s : il quitte |
| Réparation | somme tous les 60 ticks ; somme fausse, conflit ou retard trop grand : `Resync` |
| Signalisation | `sf-signal --max-per-address` (64 par défaut, 0 derrière un proxy inverse) |
- Pair muet 900 ms : un petit message toutes les 150 ms, car SCTP réduit sa fenêtre et bloquerait la reprise.

### Réseau d'essai
Le même jeu se rejoue sous huit profils (`cargo xtask net-stress [--real]`, `sf-session/src/stress.rs`).
| Outil | Rôle |
| --- | --- |
| `LinkProfile` (`conditions.rs`) | latence, gigue, rafales de pertes, désordre, doublons, débit ; rejouable |
| `memory.rs`, `sctp.rs` | réseau en mémoire à temps virtuel, modèle de SCTP |
| `rtc/relay.rs` (feature `relay`) | vraies piles WebRTC en boucle locale, pour vérifier le modèle |

### Confiance et triche
L'hôte est le seul relais : trois couches répondent à un joueur ou un hôte modifié.
| Couche | Ce qu'elle fait |
| --- | --- |
| Bornes | tailles de réglages, salon, carte et `Resync` refusées avant d'allouer (`decompress_within`) |
| Garde de débit (`guard.rs`) | par pair avant décodage ; fautes en points, exclusion au seuil ; `Hello` sous 10 s |
| Confiance signée | clé ed25519 par session, journal scellé (`chain.rs`, `journal.rs`) et votes de somme (`council.rs`) |
- Un client ne joue que ce qui est prouvé ; des sommes contradictoires ou une majorité contre l'hôte arrêtent la partie.
- Code de table (menu de pause) : des joueurs qui lisent des codes différents ne sont pas à la même table.
- Non couvert : l'hôte choisit la graine (vent connu), peut retenir des messages ou exclure, et occuper des sièges avec ses clés.
- Non couvert aussi : à deux, pas de majorité ; un parti en construction reste compté ; un robot de visée est indétectable.

## Jeu à proximité (Bluetooth)
Sans accès en ligne, "En ligne" passe par le BLE : `NearbyTransport` (`sf-net/src/nearby/`) implémente le même `Transport`.
```mermaid
flowchart LR
    Sondes -->|"serveur joignable ou inconnu"| Internet
    Sondes -->|"injoignable, Bluetooth présent"| Bluetooth
    Sondes -->|"injoignable, Bluetooth absent"| Rien["En ligne masqué"]
```
- L'hôte est périphérique GATT (UUID `5af1dNNN-7c2e-4b6a-9d3e-2f0c8a51b601`), l'invité central ; 4 joueurs au plus (`MAX_NEARBY_PLAYERS`).
- La radio perd et désordonne : trames `Knock`, `Open`, `Data`, `Ack`, `Fast` ; la taille se négocie à la baisse.
- Liaison non chiffrée : tout appareil à portée peut lire la carte ou prendre une place. Jamais essayé entre deux appareils.

## Rendu
L'image se compose du fond vers l'interface.
```mermaid
flowchart LR
    Ciel["Ciel, îles, mer"] --> Nuages["Nuages, météo"] --> Monde["Texture du monde"] --> Decor["Décor riche"] --> Scene["Unités, projectiles, effets"] --> HUD["HUD, tactile"] --> Voile
```
| Effet | Règle |
| --- | --- |
| Lots | un trait passe par `draw_segment` (`gfx.rs`) ; un mélange additif ne s'ouvre que pour une lumière |
| Ombre des grottes (`shade.rs`) | paliers selon la distance au ciel ; un repeint partiel égale un repeint complet |
| Web et mobile | `sharp_shader.rs` remplace le shader `mediump` de raylib par un `highp` ; finir un mode shader par `apply()` |
| Ambiance (`ambience.rs`) | grains de matière tirés dans la vue ; rien sans animations ou sans particules |
| Unités au repos (`idle.rs`) | respiration, clignement, regard vers l'unité active ; moteurs qui vibrent |
| Nuages, feuillage | `cloud.rs` et `foliage.rs` : purement visuels, la simulation n'en lit rien |

## Captures sans fenêtre
`cargo xtask shots` rend des planches depuis la version web, sans fenêtre native (`web/scripts/game-shots.ts`).
- Vitrine : `?vitrine=<nom>&graine=<n>` joue une arme, un véhicule ou un largage (`showcase.rs`) ; absente de la release.
- La planche est écrite dans `target/captures/<nom>/planche.png` ; mode d'emploi dans la compétence `sandfight-visuel`.

## Langues
`sf-lang` porte la langue courante et un catalogue par langue ; la clé est le texte français du code.
| Sujet | Règle |
| --- | --- |
| Fichiers | `crates/sf-lang/data/<code>.lang` : clé, traduction, ligne vide ; les repères `{0}` restent |
| Contrôle | `tr` rend la clé si la traduction manque ; `install` refuse un fichier incomplet ou en double |
| Choix | réglage "Langue" (`language.rs`), "auto" suit le système ; langue non affichable : anglais |
| Web | fichiers copiés dans `game/lang/` ; la page choisit (`language.ts`) et pose `window.sandfightLanguage` |
- La police ne couvre que le latin et le cyrillique : une autre écriture reste hors de `Lang::drawable`.
- Nouvelle langue : mêmes clés que `en.lang`, l'ajouter à `embedded` (`catalog.rs`), à `Lang` et à `languages.txt`.
- Contrôles : `every_catalog_has_the_same_keys`, `every_translation_can_be_drawn` et `fit_audit.rs`.

## Thèmes du jour
Un `Theme` (`calendar.rs`) est une saison ou une fête ; `?theme=<nom>` le force.
- Saisons de partie (`season.rs`) : terrain Généré seulement, tous les 3 tours ; effets tirés par `hash32(tick, colonne)`.
- `web/src/lib/season.ts` et le script de `app.html` reprennent `calendar.rs` (test d'équivalence).

### Accueil vivant
Le fond du menu est une carte Petite peuplée d'habitants immortels (`home/cycle.rs`, `HomePhase`).
```mermaid
flowchart LR
    Calm -->|10 s| Alert -->|2 s| Raid -->|16 s| Lull -->|3 s| Rebuild -->|"carte rebâtie ou 16 s"| Party -->|3 s| Calm
```

## Mode dev
Le menu Développement (build debug natif) ouvre les éditeurs, un terrain d'essai, un salon simulé et l'intelligence des bots.
- "Enregistrer" (`dev/brain_*.rs`) réécrit `bots.json` et `bots.bin`, lus à la compilation.
- Essayer montre le chemin et les faits d'un bot (`Bot::path`) ; Duel joue des parties contre le cerveau enregistré.
- Chaque branche est gardée par `DEV_TOOLS`, faux en release ; les publications échouent s'il en reste (`shipped.rs`).
- Hors `dev/`, réglages, lien profond et banc, `sf-app` ne lit aucune donnée à l'exécution (`docs/ASSETS.md`).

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
- Clé d'un test : empreinte de ce qu'il peut atteindre, lue dans les objets de rustc (`suite/objects.rs`, `graph.rs`).
- Un succès est rangé dans `target/xtask/proven.bin`, commun aux espaces de travail ; un échec n'est jamais gardé.
- Lecture incomplète (format non ELF, objet illisible) : la clé couvre le binaire entier.

## Profilage
`sf-profile` enregistre où passe le temps dans les builds de débogage et avec la feature `profile` ; sinon les appels sont vides.
- Quatre mesures : portée, intervalle, compteur, marque ; une mesure neuve s'ajoute d'abord dans `catalogue.rs`.
- `cargo xtask profile record` joue une partie de bots (`sf_game::stress`) ; la même graine rejoue la même partie.
- Lecture : `report`, `frame`, `diff`, `view`, `export` (Perfetto) ; F9 écrit la boîte noire.

## Applications mobiles
Les deux applications exécutent `sf_app::run` via `sf-mobile` ; ce qui dépend du système est dans `crates/sf-app/src/platform/`.
- iOS : sans projet Xcode ; `xtask` télécharge SDL3 (version et SHA-256 fixés) et compile raylib avec `xcrun clang`.
- En arrière-plan la boucle et le son s'arrêtent : l'hôte suspend la partie, un invité qui n'entend plus l'hôte quitte.
- Android coupe la boucle à la perte du focus ; iOS ignore une simple inactivité (centre de contrôle).
- Limites : contexte GL perdu non recréé sur Android, iOS non signé, aucun essai sur appareil réel.