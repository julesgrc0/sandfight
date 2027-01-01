# Architecture

Sand Fight : artillerie 2 à 8 joueurs sur sable destructible, en natif, dans le navigateur et en pair à pair.

## Vue d'ensemble
Une flèche va d'une crate vers celle dont elle dépend ; les valeurs de jeu sont dans `settings.rs` et `tuning.rs`.
```mermaid
flowchart LR
    sim[sf-sim] --> core[sf-core] & profile[sf-profile]
    game[sf-game] --> sim & core & profile
    session[sf-session] --> game & sim & core & net[sf-net] & profile
    signal[sf-signal]
    bluetooth[sf-bluetooth] --> net
    app[sf-app] --> session & game & sim & core & profile & assets[sf-assets]
    app --> lang[sf-lang]
    app -->|"natif, mobile, web"| net
    app -->|"bureau et iOS"| bluetooth
    mobile[sf-mobile] -->|"Android et iOS"| app
    stress[tools/sf-stress] --> game
    xtask[tools/xtask] --> profile
    xtask -.->|construit| app & web
    app -.->|sandfight.wasm| web
```
- Seuls sf-app, sf-bluetooth et les backends de sf-net touchent à la plateforme.
- Seul JavaScript côté jeu : `crates/sf-app/js/sf_net.js`.

## Écrans
`next_screen` (`screens.rs`) est la seule table de transitions.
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
- Settings, Skins et Failed s'ouvrent depuis plusieurs écrans et reviennent à l'origine.
- Build sert au dessin et au tracé de la forme ; le terrain Généré y passe et lance la partie au premier tick.

## Page de jeu (web)
`/play` charge le jeu en plein écran, en paysage (verrouillé, sinon scène tournée).
```mermaid
stateDiagram-v2
    [*] --> loading
    loading --> playing : postRun du module
    loading --> error : script introuvable ou abandon
    playing --> error : abandon ou WebAssembly.RuntimeError
```
La page se recharge après une rotation mal mesurée sans perdre la partie (`resume.ts`).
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
- Closure renomme les propriétés : tout nom partagé entre la page et `sf_net.js` va dans `js/externs.js`.
- iPhone couché avec barre d'outils : la marge de l'encoche est appliquée des deux côtés (`reachableInsets`, `mobile.ts`).
- La release n'a aucun message de panique : la page affiche "Le jeu s'est arrêté" (`crash.ts`).
- Chrome iOS et le toucher ont des contournements dans `web/src/lib/play/` : les essayer avant d'y toucher.

## Déroulé d'une partie
`Game::step(&TickInput)` tourne à 60 ticks par seconde ; seule l'intention du joueur actif y entre.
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
    Resolve --> TurnIntro : 90 ticks calmes (30 à 420)
    Resolve --> Action : pilule, retour au départ
    Resolve --> TimeChoice : pilule, seconde action finie
    TimeChoice --> TurnIntro : futur choisi
    TimeChoice --> Resolve : propriétaire parti
    Resolve --> RoundOver : un seul camp en vie
    TimeChoice --> RoundOver : un seul camp en vie
    RoundOver --> Settle : manche suivante, 240 ticks
    RoundOver --> MatchOver : manches gagnantes atteintes
```
La pilule temporelle joue deux actions depuis le même instant, puis le joueur choisit un futur (`time_split.rs`).
```mermaid
stateDiagram-v2
    [*] --> First : pilule avalée
    First --> Second : résolution finie, retour au départ
    Second --> Choice : résolution finie, phase TimeChoice
    Choice --> [*] : tir après 20 ticks, ou 600 ticks
```
- Calme : explosion, mouvement ou caisse qui tombe le remet à zéro ; il compte dès `Retreat`.
- Pendant cette pause, une tourelle en alerte ne tire pas et les prévisions des bots la sautent.
- Tout nouvel état est sauvegardé (`SAVE_VERSION` 17), haché et validé au chargement : le réseau envoie la sauvegarde.
- L'instant gardé par la pilule est borné (`MAX_FROZEN`) avant décompression.
- Caverne : ni avion, ni frappe aérienne, napalm, bombe atomique, saison ou véhicule.

## Caméra
La caméra libre ne revient seule que dans quatre cas (`camera_mode.rs`).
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
- Hors du tour local, le spectateur (`spectator.rs`) prend le relais.
- Web : `sf_wheel_delta` lit la molette brute, car GLFW arrondit chaque événement à un cran.
- Accélération : partie locale sans humain vivant seulement, jamais en ligne.

## Commandes tactiles
La manette à l'écran garde ses boutons ; ceux sans effet sont grisés (`touch_view.rs`).
Les boutons ronds ne portent aucun mot, sur aucun écran ni dans aucune langue : le symbole seul, centré et agrandi (`symbol_reach`) ; les icônes et le chiffre de la mèche restent.
Aides en jeu (réglage général, activé par défaut) : phrase avec la commande près d'un véhicule ou d'une charge, au doigt comme ailleurs, toujours dans le tutoriel ; en bataille au doigt, rappel au premier tour jusqu'à la première action ou 6 s.
Tutoriel au doigt : chaque consigne de l'étape, avec son symbole, sur deux rangées au plus (`lesson_zone`, `lesson_chips`) : entre les manettes, sinon au-dessus (la phrase restant entre elles si elle n'y tient pas), sous le panneau quand elles couvriraient l'élève ou une cible, et la caméra les évite ; la phrase du véhicule y remplace Entrer ou Sortir.
- Un appui plus court qu'une image ou qu'un tick est retenu puis rejoué (`controls.rs`).
- En mission : ni `+` ni `-` (pincement), la vue dégage l'élève, un bouton sur un soldat devient translucide ; le pavé est opaque.
- Visée fine : interrupteur 4 fois plus lent (au doigt, Triangle tenu 0,5 s, cercle de progression ; Maj ou L2/R2 sinon) ; message 2 s au plus une fois par partie, effacé dès qu'elle s'éteint et posé hors de la manette, angle et graduation tant qu'elle est allumée. Appui court sur Triangle au relâchement ; s'il ne sert qu'à viser, il rappelle "Rester appuyé : visée fine".
- Vibrations (`haptics.rs`, réglage général, ligne montrée si `platform::vibration_available`) : un buzz par image au plus, le plus fort ; rien en spectateur, pour les bots, en avance rapide ou manette cachée.
- Les essais de la page lisent le pavé publié (`window.sandfightPads`, `pad_report.rs`) plutôt que ses pixels.

## États d'une unité
`Motion` (`unit.rs`) donne le mouvement ; feu, noyade et mort sont des horloges et `alive`.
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
- `Aboard` et `Driving` ne sont ni simulés ni touchés (`Unit::exposed`).

## Armes
`WeaponKind` compte 36 armes, ajoutées à la fin pour ne pas casser sauvegardes et réseau.

| Famille | Comportements | Où |
| --- | --- | --- |
| Projectiles | explosif, rebond, matière, salve, guidé | `projectile.rs`, `game.rs` |
| Tirs et coups | fusil, rafale, rayon, poing, batte, dynamite, mine | `game.rs`, `objects.rs` |
| Ciel et constructions | frappes en avion, mur, poutre, bâtiments, escalier, fort | `flyover.rs`, `building/` |
| Outils | perceuse, grappin, téléporteur, bulle, pilule | `drill.rs`, `rope.rs` |
| Marcheurs | mouton explosif, clone zombie | `walker.rs` |

La perceuse ne creuse que tant que le tir est tenu (`drill.rs`).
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
- Relâchée 180 images, elle s'arrête ; sans appui ni matière devant, le joueur tombe.

## Bâtiments
Une boule vole jusqu'au pied choisi, puis le bâtiment tombe jusqu'à un appui (`building/`).

| Bâtiment | Portée d'action | Rythme | Fin de vie |
| --- | --- | --- | --- |
| Tourelle | ennemi visible à 110 | vise 42 ticks, une balle tous les 36 | 20 balles |
| Missile de défense | 80 | un missile par gros projectile, 30 ticks | 5 missiles |
| Tesla | 45, et l'eau reliée | charge 48 ticks, repos 30 | 6 tours |
| Soufflerie | 70 devant elle | souffle continu | 6 tours |

La tourelle ne s'alerte que d'un ennemi visible qui bouge ; ses balles blessent à l'arrivée.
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
La charge de la Tesla se voit : sortir du rayon évite la décharge.
```mermaid
stateDiagram-v2
    [*] --> Repos
    Repos --> Charge : ennemi à portée ou dans l'eau reliée
    Charge --> Frappe : 48 ticks
    Charge --> Repos : plus personne
    Frappe --> Repos : repos 30 ticks
```
- La défense ralentit sa cible au quart de vitesse, sans gravité, vent ni guidage, puis la détruit.
- La décharge dans l'eau touche aussi le camp du propriétaire ; une unité n'est frappée qu'une fois par tour.
- La prévision des bots passe par le même souffle que le jeu (`gust_at`).

## Explosions et amas
Une explosion retire ou fait tomber les morceaux de terrain qu'elle détache (`cluster.rs`).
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
- Un corps d'unité n'est ni solide ni ancre.
- Une cellule `FLAG_FALLING` reste meuble : elle retombe dès que son appui part.

## Simulation des cellules
Cellules de 4 octets en chunks de 64, simulés seulement là où quelque chose a changé.
```mermaid
stateDiagram-v2
    [*] --> Endormi
    Endormi --> Eveille : cellule modifiée dans le chunk ou un voisin
    Eveille --> Eveille : rectangle sale non vide au tick suivant
    Eveille --> Endormi : rectangle sale vide
```
- Aucun RNG partagé ni flottant : `hash32` et virgule fixe, mêmes sommes en natif et en wasm.
- Invariant testé : réveiller tous les chunks à chaque tick donne le même état.

## Avions
Un survol (`Flyover`) est un calcul entier sur le tick : il freine pour larguer, puis reprend.
```mermaid
flowchart LR
    Entree --> Croisiere -->|freinage| Lent -->|"avant chaque charge"| PorteOuverte --> Largage
    Largage -->|"charge suivante"| PorteOuverte
    Largage -->|"après la dernière"| PorteFermee -->|reprise| Sortie
```
- La phase Drop attend que toutes les unités larguées soient au sol.

## Véhicules
Char, hélicoptère, foreuse et sous-marin sont tamponnés dans la grille et arrêtent les tirs (`vehicle/`).
```mermaid
stateDiagram-v2
    [*] --> Parachute : gros porteur
    Parachute --> Grounded : sol
    Parachute --> Falling : liquide
    Grounded --> Falling : appui perdu
    Falling --> Grounded : sol
    Grounded --> Flying : vol ou plongée, pilote monté
    Flying --> Landing : fin du vol ou de la plongée, salto
    Flying --> Falling : hélicoptère détruit en vol
    Flying --> Epave : sous-marin détruit en plongée
    Landing --> Grounded : retour posé, ou remontée finie
    Grounded --> Epave : PV à zéro
    Falling --> Epave : PV à zéro, arrivé au sol
    Epave --> [*] : explosion
```
Le sous-marin tire ses missiles en plongée, puis se saborde (`vehicle/submarine.rs`).
```mermaid
stateDiagram-v2
    [*] --> Flot : largué dans une eau profonde
    Flot --> Plongee : pilote à bord
    Plongee --> Flot : fin de plongée, remontée
    Plongee --> Missile : tir, un à la fois, 3 en tout
    Missile --> Plongee : missile terminé
    Missile --> Rebours : dernier missile terminé
    Rebours --> Explosion : 30 s
    Explosion --> [*]
```
- Le sous-marin n'est largué que s'il existe une eau assez profonde (`berths`).
- On entre et on sort par un salto près d'un véhicule posé, avant d'avoir tiré, une fois par tour.
- Un appui suffit à sortir : la demande attend le premier tick possible, et en vol ou en plongée le pilote descend à la pose.
- Jamais de sortie dans la lave, le feu ou l'acide ; une fin de vol par le temps laisse le pilote à bord.
- La vitesse se prend et se perd progressivement (`ease_toward`) ; caisse penchée, demi-tours et rotors animés, sauf sans animations.
- La foreuse creuse et mord tant que le tir est tenu ; les bots ne la montent pas.

## Génération de carte
Entiers seulement : la même graine donne la même carte en natif et en wasm.
```mermaid
flowchart LR
    Graine --> Biome --> Relief --> Ile --> Couches --> Cavernes --> Plan
    Plan -->|"trop de sols fermés, 4 plans au plus"| Plan
    Plan --> Structures --> Decor --> Mer --> Clusters --> Caisses
```
"Forme de la carte" : chaque joueur trace l'horizon de sa zone et la carte est générée sous la ligne (`skyline.rs`).
```mermaid
flowchart LR
    Trace["Tracé de chaque zone"] --> Ligne["Skyline : une hauteur par colonne"]
    Ligne -->|"en ligne, envoyée par l'hôte"| Bruit["Sous la ligne : bruit"]
    Bruit --> Raccord["Raccord entre zones"] --> Parois["Parois centrées sur le trait"] --> Partie
```
- Une option de carte ne change pas l'ordre des autres tirages.
- Une liaison de caverne n'est gardée que si la vraie physique permet d'y entrer et d'en revenir (`walk.rs`).

## Tutoriel
Trois niveaux par arme ou véhicule et une leçon par élément (`tutorial/`).
```mermaid
stateDiagram-v2
    [*] --> Ouvert : niveau Facile
    [*] --> Ferme : Moyen et Difficile
    Ferme --> Ouvert : niveau précédent réussi
    Ouvert --> Reussi : mission gagnée, 1 à 3 étoiles
    Reussi --> Reussi : meilleur score gardé
    Ouvert --> Ratee : soldat perdu, ou plus de munitions (au calme, ou 25 s sans progrès, STRANDED_TICKS)
    Ratee --> Ouvert : Réessayer
```
- Une étoile ouvre le niveau suivant (seuils : `Par`, `stars.rs`) ; les anciennes sauvegardes en valent une.
- Indice (ampoule, H, Triangle) : ni pause ni étoile perdue ; offert dès 2 défaites de suite sur "Mission ratée".
- En mission : angle au viseur, puissance en % sur la jauge, vent sous le panneau ; les indices les citent.
- L'élève reprend la main 15 ticks après le repos ; le repli ne reste que s'il a une bulle ou si un autre agit ensuite.
- Le repli dure tant que le tir de l'élève vole (600 ticks au plus). Missions à deux armes : Tab, Triangle ou clic droit les échangent.
- L'interface de mission a son échelle (`mission_scale`) ; panneau de 424 unités au plus, caméra qui dézoome pour garder élève et cibles.

### Élève de test
`tests/suite/pupil.rs` rejoue chaque niveau juste, puis avec une seule erreur, dans les deux sens.

| Erreur tolérée | Facile | Moyen | Difficile |
| --- | --- | --- | --- |
| angle (degrés) | 3 | 2 | 1 |
| puissance | 6 | 4 | 3 |
| position (cellules) | 4 | 3 | 2 |
| durée (ticks) | 15 | 10 | 6 |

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
- `data/bots.json` modifié à la main : relancer `cargo run -p sf-game --example pack_brains` pour `bots.bin`.
- Un changement de comportement passe par `Tuning` : les deux camps d'un duel partagent le code.
- En Faible sans mort subite, deux unités séparées par un liquide peuvent ne jamais conclure.

## Réseau et session
Lockstep en étoile : chacun rejoue le journal de l'hôte ; la grille n'est jamais envoyée en jeu.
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
| Version | `PROTOCOL_VERSION` 21 ; une variante de `Message` s'ajoute à la fin |
| Pair muet | un petit message toutes les 150 ms, sinon SCTP bloque la reprise |
| Écart | somme tous les 60 ticks, puis `Resync` |
| Triche | bornes, garde de débit, journal signé et votes (`guard.rs`, `council.rs`) |
| Essai | `cargo xtask net-stress [--real]`, huit profils réseau |

- Non couvert : l'hôte choisit la graine, peut retenir des messages, et occuper des sièges avec ses clés.
- Non couvert aussi : à deux, pas de majorité ; un robot de visée est indétectable.
- La signalisation publique bannit vers 180 connexions en 10 min : sinon, `sf-signal`.

## Jeu à proximité (Bluetooth)
Sans accès en ligne, `NearbyTransport` implémente le même `Transport` par BLE (4 joueurs).
```mermaid
flowchart LR
    Sondes -->|"serveur joignable ou inconnu"| Internet
    Sondes -->|"injoignable, Bluetooth présent"| Bluetooth
    Sondes -->|"injoignable, Bluetooth absent"| Rien["En ligne masqué"]
```
- Liaison non chiffrée ; jamais essayée entre deux appareils réels.

## Rendu
L'image se compose du fond vers l'interface ; les effets visuels ne changent jamais la simulation.
```mermaid
flowchart LR
    Ciel["Ciel, îles, mer"] --> Nuages["Nuages, météo"] --> Monde["Texture du monde"] --> Decor["Décor riche"] --> Scene["Unités, projectiles, effets"] --> Nombres["Nombres du monde"] --> HUD["HUD, tactile"] --> Voile
    Evenements["Événements du jeu"] -->|event_fx.rs| Effets["Effets datés : staging.rs"] --> Scene
    Engins["Véhicules et avions"] -->|engine_fx.rs| Scene
```
Le fond du menu est une carte vivante (`home/cycle.rs`).
```mermaid
flowchart LR
    Calm -->|10 s| Alert -->|2 s| Raid -->|16 s| Lull -->|3 s| Rebuild -->|"carte rebâtie ou 16 s"| Party -->|3 s| Calm
```
- Un repeint partiel du terrain doit égaler un repeint complet (testé).
- Web et mobile : finir un mode shader par `apply()`, pour garder le shader `highp`.
- Particules sur Aucune : zéro grain. Inclinaison : char et foreuse 42 degrés (25 sur le vide), hélicoptère 12.

### Nombres du monde
Les nombres ne se chevauchent pas : un nombre gêné monte juste au-dessus de ce qui le bloque (`battle_view/labels.rs`).
- Ordre de pose : unité active, unités, marcheurs, engins, bâtiments ; le triangle actif réserve sa place.
- Les nombres de dégâts suivent leur cible.

## Langues
La clé d'un texte est sa version française (`sf-lang`).
- Tout texte ajouté ou retiré l'est dans les 5 fichiers `crates/sf-lang/data/*.lang` ; un essai le vérifie.
- La police ne couvre que le latin et le cyrillique.

## Outillage et mobile
Essais, résident, cache des essais et profilage : compétences `sandfight-build` et `sandfight-perf`.
```mermaid
stateDiagram-v2
    [*] --> Repos : première commande test ou ci
    Repos --> Attente : fichier modifié
    Attente --> Travail : 300 ms de calme, ou commande en attente
    Travail --> Attente : fichier modifié, processus tués
    Travail --> Repos : verdict écrit
    Repos --> [*] : 30 min sans activité, xtask modifié ou resident stop
```
- Le menu Développement n'existe qu'en debug natif ; une publication échoue s'il en reste (`shipped.rs`).
- Android et iOS exécutent `sf_app::run` via `sf-mobile` ; aucun essai sur appareil réel, iOS non signé.
