# Architecture

Sand Fight est un jeu d'artillerie 2 à 8 joueurs sur un terrain de sable destructible : simulation de cellules déterministe (sf-sim), règles de jeu (sf-game), réseau pair à pair en lockstep (sf-net, sf-session), jeu à proximité en Bluetooth (sf-bluetooth), application raylib native et web (sf-app). Ce document décrit l'état actuel du code, mécanisme par mécanisme. Les valeurs chiffrées viennent du code (fichiers cités) ; les réglages par défaut sont dans `crates/sf-game/src/settings.rs` et `crates/sf-game/src/tuning.rs`.

## Vue d'ensemble des crates

```mermaid
flowchart TD
    core["sf-core : Fx 16.16, RNG, hash32, rectangles"]
    profile["sf-profile : points de mesure, enregistrements"]
    sim["sf-sim : grille, matières, chunks, explosions, clusters"]
    game["sf-game : règles, unités, armes, avions, bots, mapgen"]
    net["sf-net : transport, signalisation PeerJS"]
    signal["sf-signal : serveur de signalisation"]
    bluetooth["sf-bluetooth : radio BLE, bureau et iOS"]
    session["sf-session : lobby, lockstep, checksums, protocole"]
    assets["sf-assets : sprites, police, icônes, sons, looks"]
    app["sf-app : application raylib native et web"]
    xtask["xtask : ci, test, resident, slot, web, site, bench-dev, net-stress, profile, sheets, package, mobile"]
    web["web : site SvelteKit, page /play, crédits"]
    core --> sim
    core --> game
    profile --> sim
    profile --> game
    profile --> session
    profile --> app
    profile --> xtask
    sim --> game
    game --> session
    net --> session
    net --> signal
    net --> bluetooth
    bluetooth --> app
    session --> app
    game --> app
    sim --> app
    assets --> app
    net --> app
    xtask -.-> app
    xtask -.-> web
    app -.->|"sandfight.wasm et sandfight.js"| web
```

Règle d'or : seuls sf-app, sf-bluetooth et les backends de sf-net touchent à la plateforme. Simulation, jeu et session tournent sans fenêtre ni réseau et se testent en CI. La seule exception en JavaScript est `crates/sf-app/js/sf_net.js` (WebSocket, RTCPeerConnection, Web Bluetooth, localStorage, gestes utilisateur) pour la cible `wasm32-unknown-emscripten`.

| Crate | Rôle |
|---|---|
| `sf-core` | virgule fixe `Fx` 16.16, vecteurs, angles, `Rng` et `hash32`, rectangles, hasher d'état |
| `sf-profile` | portées, compteurs, marques et intervalles, format `.sfprof`, reconstruction des images ; vide dans la version publiée |
| `sf-sim` | `World` (grille 4 octets par cellule), 20 matières, chunks 64x64, explosions, particules, clusters, encodages, palette de rendu |
| `sf-game` | `Game::step`, unités, armes, projectiles, engins (`vehicle/`), avions, caisses, bots, génération de carte (`mapgen/`), missions et leçons du tutoriel (`tutorial/`), décor en sprites (`scene.rs`), sauvegarde |
| `sf-net` | transports (mémoire, WebRTC natif, WebRTC navigateur) à deux voies, fiable et rapide, fragmentation, LZ4, signalisation, codes et liens ; transport à proximité sans entrées ni sorties (`nearby/`) |
| `sf-bluetooth` | radio BLE de Linux, Windows, macOS et iOS derrière le contrat `Radio` de `sf-net` ; vide sur les autres cibles |
| `sf-signal` | serveur de signalisation compatible PeerJS (CI, dev hors ligne, auto-hébergement) |
| `tools/sf-stress` | scénarios de stress de la simulation en ligne de commande, comptés par `cargo xtask perf check` |
| `sf-session` | salon, construction, journal de partie écrit par le joueur actif, checksums, réparation par différence, protocole |
| `sf-assets` | données texte embarquées (`.sfs`, `.sfx`, `chat.sft`), police, icônes Lucide, looks saisonniers |
| `sf-app` | écrans, rendu, entrées, audio, mode dev, banc de mesure |
| `tools/xtask` | `cargo xtask ci / test / resident / slot / web / site / bench-dev / net-stress / profile / sheets / package / mobile` : CI locale en parallèle, lanceur de tests avec un verdict par test (`suite/`), résident qui vérifie chaque enregistrement (`resident.rs`), espaces de travail permanents (`slot/`, dont le `target` d'un emplacement neuf est une copie liée du plus proche), budget de taille du bundle (`budget.rs`), surveillance des sources (`watch.rs`), banc réseau (`net_stress.rs`), enregistrement et lecture des profils (`profile/`) |

## Cycle de vie de l'application et des écrans

Le type `Screen` (`crates/sf-app/src/screens.rs`) porte l'écran courant ; la pause, les réglages et l'apparence empilent l'écran d'origine pour y revenir. Le fond des menus est une vraie carte générée (`backdrop.rs`) ; Échap ou Retour remonte d'un niveau, une navigation clavier ou manette (`nav.rs`) alimente les mêmes boutons.

```mermaid
stateDiagram-v2
    [*] --> Menu
    Menu --> PlayMenu : Jouer
    Menu --> Settings : Réglages
    Menu --> Dev : Développement (build debug natif uniquement)
    PlayMenu --> LocalSetup : Locale
    PlayMenu --> OnlineMenu : En ligne (internet ou Bluetooth)
    PlayMenu --> Tutorial : Tutoriel
    Tutorial --> Mission : carte d'une arme
    Mission --> MissionEnd : mission gagnée ou perdue
    MissionEnd --> Mission : suivante ou rejouer
    MissionEnd --> Tutorial : liste
    Tutorial --> Lesson : carte d'un élément
    Lesson --> LessonEnd : leçon réussie
    LessonEnd --> Lesson : suivante ou expérimenter
    LessonEnd --> Tutorial : liste
    Mission --> Paused : Échap
    Lesson --> Paused : Échap
    Paused --> Tutorial : quitter la mission ou la leçon
    OnlineMenu --> HostLobby : Héberger
    OnlineMenu --> JoinForm : Rejoindre
    JoinForm --> ClientLobby : connexion
    OnlineMenu --> NearbyList : Rejoindre (Bluetooth)
    OnlineMenu --> ClientLobby : partie choisie dans le navigateur
    NearbyList --> ClientLobby : partie choisie
    LocalSetup --> Build : Lancer, terrain Dessiné
    LocalSetup --> Battle : Lancer, terrain Généré
    HostLobby --> Build : terrain Dessiné
    HostLobby --> Battle : terrain Généré
    ClientLobby --> Build
    ClientLobby --> Battle
    Build --> Battle : BuildDone
    Battle --> RoundEnd : RoundOver
    RoundEnd --> Build : manche suivante, terrain Dessiné
    RoundEnd --> Battle : manche suivante, terrain Généré
    Battle --> MatchEnd : MatchOver
    MatchEnd --> Menu
    Battle --> Paused : Échap
    Paused --> Battle : Reprendre
    Paused --> Menu : Abandonner
    Dev --> DevSprites
    Dev --> DevSounds
    Dev --> DevChat
    Failed --> OnlineMenu
```

- Menu principal : Jouer, Réglages, Quitter (plus Développement en natif debug). Sous-menu Jouer : Locale, En ligne, Tutoriel (En ligne disparaît sans internet ni Bluetooth, voir Jeu à proximité). Sous-menu En ligne : Héberger, Rejoindre.
- Réglages : quatre onglets Général (volume Coupe, 25, 50, 75, 100 pour cent, défaut 75), Graphismes (préréglages Économie, Équilibré, Qualité, Ultra puis options), Clavier, Manette. Fichier JSON versionné avec `#[serde(default)]` partout ; natif : écriture atomique dans le dossier de configuration ; web : `localStorage` clé `sandfight.settings`. Les réglages graphiques ne touchent jamais l'état de jeu : deux joueurs avec des réglages différents restent synchronisés.
- Mise en page : `setup_layout.rs` place la page de création, commune à la partie locale et au salon : barre Retour, titre et Lancer, puis à gauche les joueurs et les règles, à droite la carte (mode, aperçu, options en deux colonnes) ; si les deux colonnes ne tiennent pas, trois onglets Carte, Joueurs et Règles avec une liste à défilement (`list_scroll.rs`). Chaque option est un champ (`SetupField`) : icône, nom, valeur et liste de choix, ou interrupteur. `map_preview.rs` calcule la carte de la graine affichée, celle qui sera jouée, dans un fil séparé en natif et après 350 ms sans changement sur le web ; l'image est recadrée sur l'île, la mer coupée ou prolongée sur les côtés pour remplir le cadre. Autres menus : `compact_plan.rs` (écran compact : moins de 240 unités de haut ou 360 de large, barre du haut, onglets), `fit.rs` (texte garde, coupe en deux lignes au dernier espace qui tient, sinon tronque avec "..." ; le test `every_static_label_fits_its_box` garantit que les libelles statiques tiennent à 800x600).
- De 2 à 8 joueurs : la carte Joueurs montre 4 lignes et défile (`list_scroll.rs`) quand les places, plus la ligne Ajouter, ou les noms du salon ne tiennent pas ; le focus clavier ou manette au bord de la liste la fait défiler. Une partie en ligne a 8 places par internet, 4 en Bluetooth, et se lance dès 2 joueurs. Au-delà de 4 joueurs, la barre du haut porte deux rangées de 4 barres de vie et ce qui est placé dessous descend d'autant.
- Tactile : boutons de menu de 22 unités (44 px CSS à l'échelle 2), écarts de 4 unités ; échelle d'interface 2 des 960 x 600 ; sur le web la taille vient de la page (voir Page de jeu). Les titres d'écran sont posés sur une plaque (carte) et le libellé de la courbe de tir est court.
- Style : cartes avec bordure de 2 unités et ombre dure de 4, boutons dessinés par `widget_style.rs` (survol, appui, focus), absents quand ils n'auraient pas d'effet (siège à ajouter, lancement ou connexion impossibles, remplacés au besoin par un texte discret ; sur la page de création, une option fermée reste affichée en grisé avec la valeur Sans), le focus suivant alors l'élément resté au plus près (`NavState`), icônes Lucide, police pixel en facteur entier. Chaque changement d'écran lance un voile de la couleur du fond qui s'efface en 0,25 s.

## Page de jeu (web)

La page `/play` (`web/src/routes/play/+page.svelte`) charge le jeu dans un canvas qui remplit la fenêtre. Ses états sont les phases du chargement (`Phase` dans `stage.ts`) ; le jeu, le chargement et les erreurs s'affichent toujours en paysage, par verrouillage de l'écran quand le navigateur le permet, sinon dans une scène tournée d'un quart de tour.

```mermaid
stateDiagram-v2
    [*] --> loading
    loading --> playing : postRun du module
    loading --> error : script introuvable ou abandon du module
    playing --> error : abandon du module
```

- Portrait : `PORTRAIT_QUERY` = `(max-aspect-ratio: 4/5) and (pointer: coarse)` (`mobile.ts`) ; une fenêtre tactile presque carrée et un ordinateur à souris ne sont pas tournés. En portrait le jeu est couché et garde les proportions de la page : `stageScale` donne une échelle unique aux deux axes, `stageSize` la taille du jeu (les côtés de la page divisés par l'échelle, arrondis au-dessus), si bien que la scène couvre la page sans bande. La page mesurée est la partie vraiment visible (`visiblePage`) : quand une barre du navigateur couvre le bas du conteneur, les dimensions de `visualViewport`, arrondies au-dessous, l'emportent, sauf sous un zoom ou quand la vue fait moins de la moitié de la page (clavier). Sans barres du navigateur l'échelle vaut 1 et le jeu a déjà la taille couchée. Avec des barres, la page est plus courte que le grand côté de l'écran (`screen`, lu dans les deux sens) : l'échelle est le plus grand nombre de pixels réels par pixel du jeu (`devicePixelRatio`) qui tient dans le rapport page sur écran, pour des proportions justes et des pixels entiers, au prix d'un redimensionnement du jeu à la rotation. Une fenêtre partagée sur tablette, plus étroite que l'écran, garde l'échelle 1. La page tourne la scène (jeu, diagnostic, voile de chargement ou d'erreur) d'un quart de tour horaire (`quarter-turn.ts`) : le haut du jeu contre le bord droit de l'écran, sa gauche en haut. Un point écran (X, Y) devient le point jeu (Y / échelle, (largeur de page - X) / échelle). emscripten, GLFW et `sf_net.js` calculent `clientX` moins le rectangle du canvas : `turnInput` leur donne un `getBoundingClientRect` tourné et réécrit, en capture sur `window`, les coordonnées des événements souris et tactiles fiables ; les événements synthétiques (`splitLiftedTouches`, `releaseLostButtons`), déjà tournés, sont ignorés. Les marges de zones sûres passées au jeu tournent aussi, divisées par l'échelle (`turnSafeArea`), comme la levée de la scène au-dessus du clavier (`raiseStage`).
- Taille CSS : la page seule la décide. Elle la pose sur le conteneur du canvas (GLFW efface `style.width` et `style.height` du canvas lui-même) après `resize`, `visualViewport`, changement d'orientation, `focusout` ou un changement de taille du conteneur (`ResizeObserver`). Après un changement d'orientation elle mesure à nouveau 300 ms plus tard (iOS finit l'animation après l'événement). Une page qui a défilé est ramenée à 0,0, sauf champ actif. Le clavier du téléphone ne redimensionne pas le jeu : avec un champ de texte actif, une mesure de même largeur et de hauteur visible moindre est ignorée (`keyboardOnly`). Si la largeur change (rotation), la page retire le focus et mesure ; si la hauteur visible revient (Retour sur Android ferme le clavier sans retirer le focus), elle mesure normalement.
- Taille en pixels : `web.rs` seul la change, en pixels CSS (la fenêtre raylib n'est `resizable` qu'en natif). À chaque image `ResizeGate` (`resize.rs`) reçoit la taille CSS, gardée par un `ResizeObserver` de `sf_net.js` (`sf_canvas_size`, qui la lit une seule fois avec `getBoundingClientRect` au premier appel, puis ne lit plus la page), et n'appelle `set_window_size` qu'une fois la même taille vue deux images de suite. La taille CSS est aussi appliquée avant la première image ; si raylib ne suit pas une demande (GLFW d'emscripten a déjà cette taille, par exemple après un plein écran pris pendant la création de la fenêtre, avant que raylib ait posé son rappel, et ne le rappelle donc pas), `apply_size` passe par une taille d'un pixel plus haute puis revient, dans la même image.
- Écran couvert : `app.html` déclare `viewport-fit=cover` dès le HTML servi, pour que Chrome iOS ne rentre pas la vue des zones sûres ; l'accueil, les crédits et les toasts gardent leurs contenus hors de l'îlot avec `env(safe-area-inset-*)`. Si une page en paysage reste plus étroite d'au moins 30 px que le grand côté de l'écran alors que toutes les zones sûres valent 0 (`coverLost`), `renewCover` retire `viewport-fit=cover` puis le remet 120 ms plus tard (`COVER_HOLD`), deux mutations que Chrome relit. La vérification attend que la page soit stable : chaque mesure et chaque `touchend` relancent une attente de 400 ms (`COVER_SETTLE`), sans effet pendant un retrait, pour que les marges d'iOS aient le temps d'arriver et que le retrait ne tombe pas en pleine animation de rotation. Elle ne lit la page que sur pointeur grossier sans champ actif. Après un essai, `createCoverGuard` en relance la vérification de lui-même ; il s'arrête après 3 essais et repart quand la page couvre de nouveau l'écran ou que l'orientation change. Quitter la page annule les minuteries et remet `cover`. Après une rotation, Chrome iOS peut aussi garder une vue de toute la largeur (784 px sur un écran de 852) mais décaler son contenu de la marge de l'îlot, quel que soit `viewport-fit` : la fenêtre mesure 725 px, les marges d'`env()` sont justes, et retirer `cover` n'y changerait rien. Règle (`islandGap`) : en paysage, sur pointeur grossier, si la plus grande marge latérale n'est pas nulle et que la fenêtre est plus étroite que le grand côté de l'écran d'au moins 30 px de plus que cette marge, la bande vaut les marges gauche et droite. Ni le débordement du conteneur ni le défilement de la page n'ont ramené le dessin sous l'îlot sur un appareil réel : la page se recharge et le jeu reprend où il en était (voir Reprise après rotation). Tant que le rechargement n'est pas possible, le jeu garde toute sa surface visible à côté de la bande. Le diagnostic (`?diag`) donne la bande, la taille de la fenêtre externe et `recharge oui` quand la page vient d'être rechargée pour cette raison.
- Toucher : à l'arrivée sur `/play` avec un pointeur grossier, si le toucher sur le lien est encore valable (`navigator.userActivation`), la page demande aussitôt le plein écran et le verrouillage en paysage ; sinon le premier toucher demande le plein écran, puis le verrouillage en paysage s'il est accordé ; un refus est ignoré. Après une sortie du plein écran (geste sur iPad ou Android), le `touchend` suivant le redemande, au plus une fois toutes les 2 s (`createFullscreenKeeper`).
- Gestes de page : Chrome iOS ignore `user-scalable=no`, donc `blockPageGestures` annule `gesturestart`, `gesturechange`, `dblclick` et `touchmove` (sauf dans un champ de texte), et `lockScroll` fige `html` et `body` tant que `/play` est montée.
- Boutons de souris (`buttons.ts`) : GLFW n'écoute le relâchement que sur le canvas. Un bouton pressé sur le canvas et relâché ailleurs, ou encore tenu quand la fenêtre perd le focus, reçoit un `mouseup` synthétique sur le canvas.
- Manettes : `sf_net.js` redéfinit `emscripten_sample_gamepad_data`, que raylib appelle à chaque image. Sans manette connue (`gamepadconnected` moins `gamepaddisconnected`, plus une lecture au démarrage), il rend une liste vide sans appeler `navigator.getGamepads`. Il réussit quand même : en échec, emscripten refuserait à raylib ses rappels de branchement.
- Diagnostic du toucher : `/play?diag` seulement, `Diagnostic.svelte` pose un calque sans effet sur le toucher (mesures de la page et du canevas, un point par `touchstart`, jaune sur le canevas et rouge ailleurs, repères aux coins et au bord bas) ; rien n'est envoyé ni enregistré (`diagnostic.ts`).
- Autres gardes : `splitLiftedTouches` (un `touchend` par doigt levé, aussi pour `touchcancel` ; l'événement est un `Event` dont les champs sont posés à la main, WebKit refusant des tableaux au constructeur `TouchEvent`), `lockViewport` (pas de zoom), `trackAudioContexts` et `leaveAction` (son coupé et page rechargée en quittant).

### Reprise après rotation

La page détecte la bande, le jeu garde son état, la page se recharge, le jeu le reprend (`web/src/lib/play/resume.ts`, `crates/sf-app/src/resume.rs`, `app/reload.rs`).

```mermaid
sequenceDiagram
    participant P as Page
    participant J as Jeu
    P->>P: vérification différée : bande (islandGap)
    J->>P: wanted() à chaque image
    J->>J: Kept, postcard, LZ4
    J->>P: sessionStorage sandfight.resume, reload()
    P->>P: marqueur sandfight.turned, location.reload()
    J->>J: au démarrage : lit et efface, revive()
```

Contrat : `window.sandfightResume` porte `wanted()` et `reload()`, qui rend vrai seulement si la page se recharge ; sinon, `sf_resume_keep` retire l'état qu'il vient d'écrire et rend 0, pour qu'un rechargement manuel ne ramène jamais une ancienne partie ; `sf_resume_wanted`, `sf_resume_keep` et `sf_resume_take` (`sf_net.js`) le lient au jeu, et `externs.js` déclare ces noms. L'état porte la version du jeu et une somme de contrôle ; il est effacé dès sa lecture, et tout état illisible, d'une autre version ou incohérent donne le menu. La validation entière précède toute écriture dans `App`.

| Où | Repris |
|---|---|
| Menus, Réglages, Tenues, page Locale, Rejoindre, Tutoriel | même écran, `LocalSetup`, code et nom saisis, onglet du tutoriel |
| Partie locale, pause, fin de manche, fin de match | même écran, `Game::save`, sièges, résumé de manche, vainqueur ; les bots sont recréés |
| Dessin du terrain | zones rendues, dessin en cours, siège, temps restant ; la carte du joueur est remontrée |
| Mission, leçon et leur fin | la même, reprise au début |
| Écrans de développement | menu |
| En ligne, terrain d'essai, enregistrement de profil | pas de rechargement : la demande reste levée et s'applique au retour |

La page ne demande qu'une fois par rotation : le marqueur `sandfight.turned` empêche d'insister quand la bande survit au rechargement. Tant que le jeu ne tourne pas (chargement), elle se recharge sans l'attendre. En cas d'erreur du jeu ou de `sessionStorage` refusé, elle ne recharge pas. Une écriture refusée (stockage plein) n'est pas retentée tant que la demande reste levée. Pendant une bataille locale, tant qu'un tir est en charge, le jeu ne garde rien : la demande reste levée et s'applique après le tir, qui ne part donc jamais tout seul à la reprise ; en pause, la charge est gardée avec la partie.

Limites : la mémoire des bots, l'onglet des Réglages, le pinceau et la caméra repartent de zéro ; le son et le plein écran reviennent au toucher suivant.

### Construction de la version publiée

`[profile.web]` compile en taille (`opt-level = "z"`, LTO `thin`) ; la simulation, les règles et les crates qu'elles appellent restent en `opt-level = 3`, sf-app et raylib en `"s"`. Hors natif, raylib n'embarque que les modules et les formats que le jeu appelle (options dans `crates/sf-app/Cargo.toml`). `build.rs` ajoute au lien, sauf en `opt-level` 0 ou 1 (`cargo xtask web --watch`), `-O3`, Closure et `-sENVIRONMENT=web`.

Closure raccourcit les noms de propriétés de `sf_net.js` et du JavaScript d'emscripten et de raylib. Tout nom que la page et `sf_net.js` partagent (`web/src/app.d.ts`) doit être déclaré dans `crates/sf-app/js/externs.js`, sinon il est renommé d'un seul côté sans erreur de construction. `cargo xtask web --release` refuse un `sandfight.js` où manque `sandfightText`, `sandfightSafeArea` ou `sandfightHardware` (`require_page_bridge`, `xtask/src/shipped.rs`).

`web.rs` définit `glfwGetProcAddress`, qui rend nul : la version d'emscripten retient toutes les fonctions GL au lien (environ 10 Ko), et `rlLoadExtensions` ne s'en sert pas en WebGL 2.

### Clavier du téléphone

Le jeu dessine ses champs de texte ; iOS n'ouvre son clavier que pour un vrai champ touché. Sur l'écran Rejoindre, avec un pointeur grossier et le pont présent, `text_bridge.rs` encode les champs (rectangle, libellé, valeur, longueur en octets) et `sf_net.js` les passe à `window.sandfightText` (`text.ts`), qui pose des `<input>` transparents par-dessus.

```mermaid
sequenceDiagram
    participant J as Jeu (app.rs)
    participant P as Page (text.ts)
    participant C as Clavier du téléphone
    J->>P: show(champs), après le dessin de l'écran
    C->>P: saisie dans l'input touché
    J->>P: read()
    P->>J: champ actif, valeurs
    J->>P: hide(), en quittant l'écran
```

La page coupe la valeur à la limite en octets, arrête les touches des inputs avant qu'elles n'atteignent le jeu, ferme le clavier sur Entrée (hors composition), Échap ou un toucher hors d'un champ, rend le focus au canvas et remonte la scène quand le clavier cacherait le champ actif, le long de l'axe du jeu qui pointe vers le haut de l'écran (vertical à plat, horizontal en scène tournée). Sinon (natif, souris) la saisie reste celle de raygui.

### Matériel

En mode de commandes tactiles automatique, la manette à l'écran se cache devant une manette ou un clavier (`hardware.rs`), et le toucher suivant le débranchement la remontre (sur un pointeur grossier elle revient dès le débranchement). La manette est celle que raylib voit (un navigateur ne la signale qu'après un premier appui sur un bouton). La dernière entrée l'emporte : un clavier vu (une touche appuyée) reste présent sans limite de temps, jusqu'au prochain toucher de l'écran. Une déclaration (détection Android, ou `window.sandfightHardware.keyboard` sur le web, qu'aucun code du dépôt ne pose) garde la priorité sur le toucher. Le mode Toujours ignore le matériel. Le mode Jamais cache la manette, sauf le bouton Pause sur un pointeur grossier sans clavier ni manette.

## Déroulé d'une partie

`Game` expose `Game::step(&TickInput)` à 60 ticks par seconde (`TICKS_PER_SECOND`). Seule l'intention du joueur actif entre dans `TickInput` (boutons maintenus, angle, arme, cible, mèche). Toute la partie, grille comprise, est sérialisable (`save.rs`, `SAVE_VERSION` 12).

```mermaid
stateDiagram-v2
    [*] --> Genese
    Genese --> Settle : carte prête
    Settle --> Drop : matières stabilisées, 300 ticks au plus
    Drop --> TurnIntro : caverne, unités apparues et posées
    Drop --> TurnIntro : unités au sol, 1500 ticks au plus
    TurnIntro --> Action : 90 ticks, 300 au plus avec ravitaillement
    Action --> Retreat : tir
    Action --> Resolve : temps écoulé
    Retreat --> Resolve : 3 s par défaut
    Resolve --> Action : pilule temporelle, retour au départ après la première action
    Resolve --> TimeChoice : pilule temporelle, fin de la seconde action
    TimeChoice --> TurnIntro : futur choisi, 600 ticks au plus
    TimeChoice --> RoundOver : un seul camp en vie dans le futur choisi
    TimeChoice --> Resolve : départ du propriétaire de la pilule
    Resolve --> TurnIntro : stable, 30 à 360 ticks
    Resolve --> RoundOver : un seul camp en vie
    RoundOver --> Settle : manche suivante, 240 ticks
    RoundOver --> MatchOver : manches gagnantes atteintes
    MatchOver --> [*]
```

Ordre d'un tick (`Game::step`) : retrait des corps de la grille ; commandes et entrée de l'action (dont le tir) ; avions ; unités ; foreuse ; corde ; clones ; projectiles ; mines ; caisses ; saison ; tamponnage des corps (unités et clones) ; simulation de la grille ; lâcher de la foreuse ou de la corde dont le porteur ne la tient plus ; passage de phase ; ouverture de la séparation temporelle. La corde avance donc après les unités, et les clones explosent avant le vol des projectiles. En `TimeChoice`, le tick se réduit à l'entrée du choix, au décalage des survols et à l'échéance ; en `MatchOver`, seul le compteur de ticks avance.

- Genèse : en terrain Généré (défaut de la partie locale) `mapgen::generate_scene` produit la carte sans construction ; en terrain Dessiné, chaque joueur reçoit une bande verticale de la grille et la peint à l'aveugle pendant `build_seconds` (90 s), puis `assemble_world` assemble les zones (`zones.rs`). Le terrain Dessiné force les saisons à Désactivées.
- Settle : les matières se mettent en place (sable qui tombe, eau qui coule), au plus `SETTLE_MAX_TICKS` = 300 ticks.
- Drop : un avion de transport traverse la carte et largue les unités dans l'ordre de son vol ; manche impaire depuis la gauche, paire depuis la droite ; au plus `DROP_MAX_TICKS` = 1500 ticks, après quoi tout ce qui reste est largue d'un coup. Les largages se font au-dessus de l'île (`spawn::land_span`), jamais au-dessus de la mer. Sur Deux îles, les unités alternent d'île. En Caverne il n'y a pas d'avion : les unités apparaissent une à une (voir Génération de carte), la première après `ARRIVAL_FIRST` = 30 ticks puis une tous les `ARRIVAL_STEP` = 14.
- Tour : introduction `TURN_INTRO_TICKS` = 90, prolongée jusqu'au largage de la caisse quand un ravitaillement part à ce tour (`SUPPLY_INTRO_TICKS` = 300 au plus), action de `turn_seconds` (45 s par défaut, choix 30, 45, 60), un tir par tour, retraite de `retreat_seconds` (3 s) après le tir, résolution jusqu'à ce que projectiles, clones et unités se stabilisent (30 à 360 ticks ; la résolution dure 360 ticks au plus après le dernier largage d'une frappe ou d'un bombardier, ou la fin du dernier clone). Les joueurs vivants et leurs unités tournent en rotation. Chaque joueur retrouve à son tour l'arme qu'il avait à la fin de son tour précédent (Roquette à son premier tour, à chaque nouvelle manche ou si l'unité n'a plus de munition). Le vent est tiré au début du tour (`WIND_MAX` = 10).
- Caverne (`GameSettings::is_underground` : terrain Généré et carte Caverne) : la Frappe aérienne et la Bombe atomique sont interdites (`allows` : stock à 0, absentes des caisses), les saisons sont désactivées, les caisses apparaissent au sol dans la salle et aucun engin n'est largué.
- Mort subite : à partir du tour 20 (`sudden_death_turn`) la lave monte du fond de `SUDDEN_DEATH_RISE` = 4 rangées.
- Fin de manche : quand un seul joueur a des unités vivantes ; `RoundOver` dure 240 ticks ; égalités : au plus `MAX_DRAWN_ROUNDS` = 3 manches nulles. Le match se joue en `rounds_to_win` manches gagnantes (2 par défaut). En terrain Généré la carte de la manche suivante est régénérée avec une graine dérivée de celle du monde et du numéro de manche ; en Dessiné le snapshot de départ est restauré.
- Réglages par défaut : carte Moyenne 640x324 (Petite 416x216, Grande 864x432, Immense 1280x648 ; en terrain généré la grille ajoute 320 colonnes de mer : 736x216, 960x324, 1184x432, 1600x648), 4 joueurs au plus par défaut (8 en ligne), 2 unités chacun, 100 PV (maximum `MAX_HP` = 200), vent et dégâts de chute actifs, caisses Normales, budget de construction illimité.
- Caisses : tirées au début des tours, larguées par un avion cargo puis parachutées (soin de `CRATE_HEAL` = 25 PV ou une munition, 9 au plus, pour l'unité qui la ramasse). Chaque unité a son propre inventaire, rétabli à chaque manche.

### Menu des armes

Les armes sont rangées en quatre catégories (`WeaponCategory`, `sf-game/src/weapon.rs`) : Tirs, Explosifs, Matières, Outils, soit une ligne de 5 cases chacune, 6 pour les Outils (qui ont la Bulle de protection). Une case porte un numéro distinct de l'index de l'arme : `menu_weapon` et `menu_slot` (`hud.rs`) passent de l'un à l'autre, et le curseur manette ou clavier désigne une case. `WeaponKind::ALL` garde son ordre (sauvegardes, réseau), les armes nouvelles s'ajoutant à la fin. Le menu reste fermé à une unité aux commandes d'un engin.

Le menu est centré, sous le bouton Pause, et prend la première de trois tailles qui ne recouvre ni la croix ni les boutons ronds de la manette : cases de 28 unités avec les noms de catégorie, cases de 24 avec les noms, puis cases de 24 avec une icône à la place du nom (colonne de 16). La troisième sert aussi quand aucune ne tient : sur les petits écrans tactiles, le menu recouvre alors la manette, dont les boutons masqués sont désactivés tant qu'il est ouvert.

Le panneau est une carte de l'interface et chaque case un bouton (`button_look`) : accent pour l'arme choisie, survol sous la souris ou le curseur, enfoncé tant que le clic ou le doigt est tenu, grisé sans ombre quand les munitions sont épuisées. Les munitions limitées s'affichent dans une pastille en bas à droite. Seule la case elle-même réagit au clic.

## Pilule temporelle

La pilule sépare le tour en deux actions jouées depuis le même instant (`time_split.rs`, `TimeSplit` : `First`, `Second`, puis `Choice` en phase `TimeChoice`). Pendant le choix, gauche et droite montrent l'un des deux futurs et le tir le confirme après `TIME_CHOICE_GUARD_TICKS` = 20 ticks ; au bout de `TIME_CHOICE_TICKS` = 600 ticks le futur affiché est gardé.

- État stocké : `stored` est la sauvegarde compressée en LZ4 de l'autre instant (le départ pendant la première action, le premier futur ensuite), sans séparation ni snapshot de carte. Le tick, les événements, le décor et le snapshot de carte restent ceux du présent.
- Somme : la somme d'état couvre `owner`, `stage`, `shown`, le masque des abandons et `sum`, la somme de l'état stocké ; les octets de `stored` n'en font pas partie.
- Chargement : la taille annoncée est bornée par `MAX_FROZEN` = 16 Mio avant toute décompression, une séparation imbriquée est refusée, et l'état stocké doit être cohérent avec le présent (tick, manche, réglages, joueurs, unités, dimensions, unité active, somme).
- Abandons : le départ du joueur propriétaire ferme la séparation et le futur affiché devient réel ; le départ d'un autre joueur est retenu dans un masque, réappliqué après chaque retour en arrière pour que ses unités restent mortes.
- Taille : sur carte Immense (terrain généré, 4 joueurs, graine 7), la sauvegarde pendant la seconde action pèse 3,1 Mo et le message `Resync` 411 Ko, pour une limite `MAX_MESSAGE` de 8 Mio : l'autre instant est déjà compressé, la différence avec la carte ne le réduit pas.

Affichage dans l'application :

- Apparence : `time_look` ne lit que `game.time_split()` (futur 1 cyan, futur 2 orange), donc tous les pairs voient le même futur, y compris après un `Resync`. Le monde et le premier plan du décor sont dessinés dans une texture puis sous le shader `sf-assets/data/shaders/time.fs` (`time_shader.rs`) ; l'interface est dessinée ensuite. Sans shader utilisable, la texture est seulement teintée.
- Choix : le bandeau et les boutons sont dans `time_view.rs` ; un bouton pressé vaut un tick de `LEFT`, `RIGHT` ou `FIRE`, ajouté par `controls.rs` au premier tick simulé.
- Changement de futur : à la réception de `TimeRewound`, `FutureShown` ou `FutureChosen`, les effets transitoires, l'interpolation, les bulles, les barres de vie, le guide de visée, l'aperçu du mur, les marques de puissance, le terrain affiché et le décor repartent de l'état courant ; les événements antérieurs du même tick n'ont aucun effet visible.

## Tour d'un joueur et caméra

Pendant son propre tour le joueur local est en caméra libre : glisser, molette, pincement et touches déplacent la caméra sans retour automatique. Quatre cas la reprennent (`camera_mode.rs`, `Tracking`) : le glissement initial vers l'unité active au début du tour (abandonné après 2,5 s), la marche (`Walk`), le suivi du tir jusqu'à l'impact, le suivi d'un transport. Un déplacement manuel annule le suivi du projectile. La position de repos de l'unité est retenue à l'entrée en caméra libre et à chaque déplacement manuel ; dès que le joueur local, Gauche ou Droite tenu, l'en a éloignée de 2 cases (`WALK_CELLS`), la caméra la suit, jusqu'au prochain déplacement manuel ou tir. Un mouvement subi (balançoire de grappin sans touche, chute, recul) décale la position de repos d'autant et ne compte pas. Sans marche, une caméra déplacée à la main ne revient pas. L'action `CenterOnUnit` (C, L3) recentre une fois. Le glisser ne devient un déplacement qu'au-delà de 6 pixels (`DRAG_THRESHOLD`) ; en dessous c'est un clic, différé au relâchement hors HUD. Un appui sur le HUD clique tout de suite et ne déplace jamais la caméra ; un second doigt annule le clic en attente.

```mermaid
stateDiagram-v2
    [*] --> Auto
    Auto --> Glide : début du tour local
    Glide --> Libre : arrivée ou délai de 2,5 s
    Libre --> Marche : l'unité s'éloigne de 2 cases
    Marche --> Libre : déplacement manuel
    Marche --> SuiviTir : tir du joueur local
    Libre --> SuiviTir : tir du joueur local
    SuiviTir --> Libre : impact
    SuiviTir --> Libre : déplacement manuel
    Libre --> Libre : glisser, zoom, C recentre
    Libre --> Auto : tour d'un autre ou d'un bot
    Auto --> Spectateur : plus d'unité vivante
    Spectateur --> Auto : Tir, Saut ou oeil
    Spectateur --> CameraLibre : glisser
    CameraLibre --> Spectateur : tour du joueur local
```

- Spectateur (`spectator.rs`) : on regarde quand on n'a plus d'unité vivante ou pendant le tour d'un bot ou d'un joueur distant. Plus de menu d'armes ni de touche de jeu ; une barre en bas au centre (précédent, libelle Caméra auto ou Joueur n ou Caméra libre, suivant, oeil) ; Gauche et Droite changent de joueur ; le pavé tactile se réduit à Pause, Discussion et au zoom (au repos à sa borne). Les boutons de la barre sont ceux de la manette (`draw_raised` : contour, corps à l'opacité réglée, ombre, enfoncement et onde au clic, au doigt ou à la touche, `BarPresses`), la vitesse choisie est pleine, et le libellé garde le même corps sans ombre. Un bouton sans effet n'est ni dessiné ni actif (`BarLayout::offering`) : précédent et suivant demandent deux joueurs vivants, l'oeil une caméra qui n'est pas automatique ; sa zone ne déplace toujours pas la caméra. La vitesse x1 à x4 n'existe qu'en partie locale sans unité humaine vivante.
- Cadrage des avions (`framing.rs`, `plane_framing`) : le transport pendant la phase Drop, sinon la frappe ou le bombardier encore chargés (le ravitaillement n'est pas cadré). La vue garde l'avion sous la barre du haut, anticipe la colonne visée d'un quart d'écran au plus et descend jusqu'au sol : pour le transport, le sol de la colonne du prochain largage et les unités en parachute à portée ; pour une attaque, 12 cases sous le sol visé (`TARGET_DEPTH`). Le niveau retenu est le plus grand, à partir de celui du joueur, qui fait tenir cet intervalle ; `AutoZoom` ne fait que dézoomer pendant un même cadrage puis rend le niveau du joueur. Un zoom à la main pendant le cadrage l'emporte, un déplacement à la main laisse la position au joueur. Limite : sur un petit écran et une grande carte (568x320 sur Immense au niveau 1), l'avion et le sol ne tiennent pas ensemble ; l'avion reste cadré pendant l'approche, puis dès qu'une unité est en parachute ou qu'une bombe ou un missile tombe, la vue suit le plus bas d'entre eux et le sol sous lui. Le spectateur en Caméra auto est cadré, la caméra d'un joueur choisi ne l'est pas, la caméra libre ne démarre pas de cadrage.
- Accélération (`fast_forward.rs`) : proposée en partie locale quand plus aucune unité d'un humain n'est vivante (ou qu'il n'y a que des bots), jamais en ligne ni en fin de match. La barre du spectateur porte les boutons x1 à x4 (sur une seconde rangée au-dessus si l'écran est étroit) ; les touches 1 à 4 choisissent, Haut et Bas changent d'un cran. La vitesse multiplie les ticks simulés par image (`Timestep::advance_scaled`) ainsi que les effets, les particules, le suivi de caméra et le HUD ; la discussion, les réactions, la météo et le décor restent en temps réel. Une image accélérée s'arrête après 12 ms de simulation ou dès la phase `TimeChoice`, qui se joue à x1. La vitesse revient à x1 à chaque nouvelle manche et à chaque nouvelle partie.
- Zoom entier de 1x à 6x au repos : le rendu reste pixel parfait. Le zoom affiché rejoint son niveau par un ressort critique sur le logarithme du zoom (`ZOOM_RATE`, `spring_axis` d'`anim.rs`) : départ et arrivée en douceur, environ une demi-seconde, sans dépassement, et la vitesse est conservée quand le niveau change en route. Il se cale sur l'entier sous 0,2 % d'écart et à faible vitesse ; l'ancre reste exacte pendant toute l'animation et un déplacement la décale d'autant. Sans animations l'arrivée est immédiate. La molette zoome sous le curseur et suspend le suivi. L'ancre de la molette et du pincement est calculée sans arrondi (centre plus décalage divisé par le zoom), si bien qu'un aller-retour de zoom ne fait pas glisser la vue. La sensibilité du zoom (onglet Général, `zoom_sensitivity.rs`, 25 à 300 % par pas de 25, 100 % par défaut) multiplie la molette dans un accumulateur qui n'émet que des niveaux entiers, ce qui évite qu'un pavé tactile saute un niveau à chaque événement. Sur le web, la GLFW d'emscripten arrondit chaque événement `wheel` à au moins un cran : le zoom lit donc le delta brut (`sf_wheel_delta`, `sf_net.js`, `deltaY` divisé par 100 pixels, 3 lignes ou 1 page, borné à un cran par événement), les menus et listes gardant la valeur de raylib ; l'accumulateur est vidé après 0,4 s sans molette, au changement de sens et à l'ouverture d'un menu. Le pincement est continu (`Camera::pinch`) : à chaque image le zoom est multiplié par le rapport d'écart des deux doigts élevé à la puissance sensibilité / 100, borné aux niveaux permis, la case sous le point milieu restant sous ce point après le déplacement à deux doigts. Le pincement a une zone morte : il ne s'engage que quand l'écart s'éloigne de celui de la pose d'un rapport d'au moins `PINCH_START` (1,05), si bien qu'un déplacement à deux doigts ou un tremblement ne zooment pas et ne comptent pas comme un zoom à la main ; l'image qui l'engage ne zoome pas non plus et sert de nouvelle référence, puis il reste engagé jusqu'à ce qu'un doigt se lève ou que la paire change. Tant que les doigts tiennent, le zoom peut rester entre deux niveaux (la texture du terrain est alors dimensionnée sur l'entier inférieur) ; au relâchement il rejoint l'entier le plus proche par le même ressort, ancré sur le dernier point du pincement. Sur l'interface il est ignoré comme la molette, et en bataille il compte comme un zoom à la main. En partie sur carte générée, la caméra reste dans la grille (`Camera::clamp_inside`) : le niveau minimal (`lowest_level`, recalculé à chaque image) garde la vue moins large que la grille, le bas de la vue ne dépasse jamais la dernière rangée et seul le ciel reste libre au-dessus, y compris pendant les secousses. Les cartes dessinées et la construction gardent la caméra libre (`clamp_to`).
- Toute animation avance avec le temps réel (plafonné à 0,1 s), jamais avec le nombre d'images ; la simulation garde son pas fixe (`timestep.rs`) et l'interpolation (`interp.rs`) n'est qu'un rendu.

### Caméra auto du spectateur

En Caméra auto, le spectateur suit le joueur courant, puis son tir, puis les dégâts de ce tir (`director.rs`, `Director`, logique pure). `observe` reçoit les événements visibles de chaque tick : `WeaponFired` ouvre un nouveau tir et efface le précédent, puis le tir retient les impacts (explosions, charges, rayon X) et les unités blessées ou mortes, ceux du même tick compris. `update` avance à chaque image, même quand on ne regarde pas.

```mermaid
stateDiagram-v2
    [*] --> Joueur
    Joueur --> Tir : projectile, rat ou avion chargé
    Tir --> Degats : plus rien en vol, impacts ou victimes
    Tir --> Joueur : tir sans impact ni victime
    Joueur --> Degats : arme instantanée
    Degats --> Tir : quelque chose repart
    Degats --> Joueur : 1,6 s et le tireur a bougé ou le tour a changé
```

L'étape Dégâts dure au moins `DAMAGE_SECONDS` (1,6 s), même si le tour change avant. Ensuite la vue revient au tireur s'il bouge de lui-même (saut, deux cases de marche au sol, corde, échelle ou foreuse) ou au joueur suivant ; être projeté, tomber ou glisser en vol ne compte pas. Sans unité active, elle reste sur les dégâts. `damage_framing` cadre la boîte des impacts et des victimes avec 12 cases de marge, sous la barre du haut, un niveau sous celui du joueur au plus (`AutoZoom` le lui rend ensuite) ; si la boîte ne tient pas, la vue se centre sur les impacts au niveau minimal. Le cadrage des avions reste prioritaire, un zoom à la main garde son niveau et la vue suit quand même les dégâts, un déplacement à la main passe en Caméra libre. La durée suit l'accélération ; sans animations elle reste comptée en temps de jeu. Le tour du joueur local ne change pas.

## Commandes tactiles

Pendant le dessin du terrain, un écran tactile a son bouton Pause (`build_pause`, `layout.rs`) : troisième case de la rangée d'outils, ou à gauche du minuteur quand le panneau est replié. Un appui vu pendant une image sans tick n'est pas perdu : `controls.rs` retient tout bouton pressé et tenu jusqu'au prochain tick simulé, et en mode « Toujours » la souris vaut un doigt sur la manette. La croix répond jusqu'à 0,6 fois sa taille autour de son centre, avec une zone morte d'un sixième. Pendant le forage du joueur local (`PadContext.digging`), elle répond jusqu'à 0,75 avec une zone morte d'un huitième, ce qui élargit les diagonales ; dans l'anneau ajouté, les autres boutons, le menu ouvert et le bandeau de la carte d'arme gardent la priorité. Le dessin ne change pas. Les boutons rectangulaires (L1, L2, R1, Mèche, Pause, Discussion) répondent aussi autour d'eux, jusqu'à 0,35 fois leur hauteur (`BUTTON_SLACK`) : le plus proche gagne, un point dans un bouton va toujours à ce bouton, et la marge ne déborde pas sur un menu ouvert. Précis (L2) se verrouille : un appui l'active aussitôt, l'appui suivant le libère ; si la croix a donné haut ou bas pendant l'appui qui verrouille (usage à deux doigts), le relâchement libère. Verrouillé, le bouton reste enfoncé ; le verrou tient quand Précis est au repos pendant le tour et tombe quand le bouton ou la manette disparaît, donc à la fin du tour local. Un Précis seul ne retient pas les commandes après une réinitialisation (`controls.rs`). raylib traite tous les événements en attente avant l'image et ne voit donc pas un doigt posé et levé entre deux images : chaque plateforme retient les appuis (`platform::take_touch_downs`, au plus `MAX_TOUCH_DOWNS` = 8 ; Android dans le gestionnaire d'entrée, iOS dans le filtre d'événements SDL, web par un `touchstart` dans `sf_net.js`, rien sur bureau), la liste est relevée à chaque image, écran sans manette compris, et `with_missed_taps` ajoute ceux dont le doigt n'est plus là : ils durent une image. Chaque bouton de la manette (`touch_view.rs`) suit un ressort (`BounceSpring`) qui enfonce, gonfle au relâchement et lance une onde à l'appui ; sans animations tout est instantané. Les boutons de la manette ne disparaissent pas pendant le tour du joueur (`pad_needs.rs`, `pad_show`, qui rend les parties montrées et les parties au repos). Pendant le tour local, hors choix du temps, fin de manche et fin de partie, la croix, Tir, Saut, Salto, Arme et Précis sont toujours montrés ; - et + le sont à tout moment. Ce qui n'agit pas à cet instant (phase, arme, mode de déplacement, menu d'armes, borne du zoom) est au repos : même place et même forme, à 45 % de l'opacité (`IDLE_ALPHA`, `Presence`), sans enfoncement ni onde. Un bouton au repos capte le doigt et transmet son action comme un autre, que le jeu ignore comme au clavier : une croix tenue depuis l'annonce du tour fait marcher dès l'action, mais un Tir ou un Saut déjà tenu ne part qu'à un nouvel appui. Pause est toujours là, Discussion et Mèche suivent leur effet (Mèche dès l'annonce du tour) et ne sont jamais au repos ; hors du tour local, seuls restent Pause, Discussion, - et +. Un bouton disparu absorbe les appuis de sa zone pendant 0,5 s (`PadMemory`) puis rend le terrain. En mode Auto, sur un pointeur grossier sans clavier ni manette, la manette (donc Pause) est là dès la première image, sans attendre un toucher (`PadVisibility`).

### Marges des écrans à encoche

`platform::safe_insets` est lu une fois par image puis borné à 15 % de chaque dimension (`Insets::clamped`). Android : encoche, arrondi des coins (Android 12, 29 % du rayon) et zone de geste du bas, mesurés par `GameActivity` à chaque changement de marges ou de rotation ; iOS : `SDL_GetWindowSafeArea` ; web : un élément sonde en `env(safe-area-inset-*)`, remplaçable par les variables CSS `--sf-safe-*`, lu par `sf_net.js` ; bureau : zéro. Les mises en page sont calculées à la taille de la zone sûre puis décalées (`shifted`) : `SafeScreen` pour la partie, `inset_layout` pour la construction (le panneau et la barre du haut touchent les bords, seul leur contenu rentre) et `UiResources::menu_area` pour les menus, avec des marges gauche et droite égales pour rester centrés. Le monde, le fond et les voiles occupent tout l'écran, et les zones tactiles suivent les rectangles décalés.

## États d'une unité

Une unité (`Unit`, boîte 5x9, sprite 8x10) a un mode de mouvement `Motion` (Grounded, Airborne, Parachute, Climbing, Aboard, Drilling, Roped, Driving) plus des horloges de danger. Physique en virgule fixe, gravité 0,15 cellule par tick au carré. Une unité dispose d'un saut en l'air (`AIR_JUMP`) par phase aérienne, rechargé seulement au contact du sol ou à la surface d'un liquide ; il remplace la vitesse au lieu de l'additionner, et il est interdit en parachute et dans un liquide.

```mermaid
stateDiagram-v2
    [*] --> Aboard : naissance dans l'avion
    Aboard --> Parachute : largage
    Aboard --> Airborne : apparition en caverne
    Grounded --> Driving : salto près d'un engin
    Airborne --> Driving : salto près d'un engin
    Driving --> Airborne : descente, expulsion ou engin détruit
    Driving --> Mort : abandon du joueur
    Parachute --> Grounded : atterrissage
    Grounded --> Airborne : saut ou chute
    Airborne --> Grounded : sol
    Airborne --> Climbing : direction tenue face à un mur
    Climbing --> Grounded : hissage sur le rebord
    Climbing --> Airborne : lâcher ou saut arrière
    Grounded --> Drilling : tir de la foreuse
    Airborne --> Drilling : tir de la foreuse
    Climbing --> Drilling : tir de la foreuse
    Drilling --> Airborne : second appui, fin de retraite ou recul
    Drilling --> Mort : PV à 0
    Grounded --> Roped : grappin accroché
    Airborne --> Roped : grappin accroché
    Climbing --> Roped : grappin accroché
    Roped --> Airborne : saut, corde rompue, recul, téléportation ou fin de tour
    Roped --> Drilling : tir de la foreuse
    Roped --> Mort : PV à 0
    Airborne --> Flottaison : eau, vitesse vers le bas
    Grounded --> Flottaison : entrée dans l'eau
    Flottaison --> Plongee : perte de PV dans l'eau, 60 ticks
    Plongee --> Flottaison : remontée
    Flottaison --> Grounded : sortie de l'eau
    Grounded --> Brulure : lave ou feu, 90 ticks
    Brulure --> Fuite : saut de fuite toutes les 20 ticks
    Fuite --> Grounded : colonne sûre atteinte, eau éteint
    Grounded --> HorsCarte : centre hors de la zone jouable
    HorsCarte --> Grounded : courant vers la zone jouable
    Grounded --> Mort : PV à 0
    Airborne --> Mort
    Flottaison --> Mort
    Mort --> [*]
```

- Une unité en `Driving` (comme en `Aboard`) n'est pas exposée (`Unit::exposed`) : elle n'est ni simulée, ni touchée par les projectiles, les explosions, les mines ou les dangers ; seul son engin l'est (voir Engins).
- Tombe : une unité morte et exposée ne subit plus que la gravité (`step_grave`, `unit.rs`), sans entrée, dégât, événement ni collision, et `stamp_units` ignore les morts. Elle garde sa position horizontale, traverse les liquides et descend jusqu'à un sol bloquant sous l'une de ses 3 colonnes centrales ou jusqu'au bas du monde, sans retenir la fin du tour. Posée, elle est en `Grounded`, sans vitesse, et n'écrit plus rien ; un mort en `Aboard` ne descend pas.
- Bulle de protection (`shield.rs`, `Unit.shielded`) : le tir pose la bulle, éteint le feu et finit le tour comme tout tir. Elle annule tout dégât et tout recul (explosions, fusil, Rayon X, poing, chute, noyade, lave, feu, acide, coups directs, engins) et le signale par `ShieldHit` ; elle tombe au début du prochain tour de son joueur (`fade_bubbles`) ou à son abandon. Une unité sous bulle peut encore être ensevelie ou bouger, sans perdre de PV.
- Marche : une cellule tous les 5 ticks (10 dans un liquide), marches jusqu'à 3 cellules (`MAX_STEP_UP`), sauts avant et arrière (`JUMP_FORWARD`, `JUMP_BACK`), chute avec dégâts au-delà de `SAFE_FALL_SPEED` (20 PV par unité de vitesse au-dessus). Escalade : tenir la direction face à un mur d'au moins la moitié de la hauteur de l'unité l'accroche ; une cellule toutes les 8 ticks ; ni lave, ni eau, ni unité ne s'escaladent.
- Foreuse (`drill.rs`) : le tir met l'unité en `Drilling` et la retraite dure la moitié du temps de tour restant, au moins `DRILL_MIN_TICKS` = 600 ticks. La foreuse est illimitée. Gauche, Droite, Haut et Bas donnent 8 directions, diagonales montantes et descendantes comprises, une cellule tous les `DRILL_TICKS_PER_CELL` = 4 ticks ; sans direction elle reste agrippée. Elle creuse tout ce qui est bloquant sauf le socle, laisse les liquides en place et glisse le long du socle ou du bord de grille. Un côté est pris quand une cellule bloquante, hors corps d'unité, se trouve à `DRILL_GRIP` = 2 cellules au plus dans cette direction, en ne regardant que les rangées (gauche, droite) ou les colonnes (haut, bas) de l'unité. L'unité tient quand elle a un appui en bas, ou à gauche et à droite dans son propre tunnel. Elle reste en l'air si elle tient, ou si la direction demandée mord de la matière creusable du côté poussé ; sinon elle tombe jusqu'à tenir. Un pas vers le haut n'est accepté que s'il mord ou si la position d'arrivée tient après creusage : elle ne vole pas. Une unité en `Drilling` n'a ni gravité, ni marche, ni ensevelissement, ni dégâts de chute, mais reste exposée à la noyade, à la lave, à l'acide et au courant hors carte. Feu ou Saut l'arrêtent et ramènent la retraite à sa durée normale au plus ; la fin de la retraite, la mort et le recul d'une explosion l'arrêtent aussi. Les bots creusent vers le bas `BOT_DRILL_TICKS` = 120 ticks puis appuient sur Feu.
- Grappin (`rope.rs`) : le crochet file en ligne droite sur `GRAPPLE_RANGE` = 240 cellules et prend la première cellule bloquante ; les unités ne l'arrêtent pas, un tir raté ne coûte rien. Accrochée, l'unité est en `Roped` et garde son tir : l'arme revient à la roquette. Gauche et Droite balancent, Haut et Bas règlent la longueur (`ROPE_MIN` = 8 à `ROPE_MAX` = 260), Précis avec Haut ou Bas vise, Saut lâche en conservant la vitesse. Haut est sans effet tant que l'unité ne peut pas suivre la corde qui raccourcit. Bas n'allonge la corde que si elle est tendue, à `ROPE_SLACK_MAX` = 4 cellules de mou près : une unité posée ou bloquée ne stocke pas de corde. La corde s'allonge seulement de ce qu'il faut quand l'unité est coincée ; à la longueur maximale elle ne peut plus s'allonger et l'unité peut rester bloquée en place jusqu'au saut. Seule la longueur totale est stockée ; la partie libre est cette longueur moins les segments enroulés. La corde s'enroule autour du terrain en ajoutant des points d'attache (au plus `ROPE_MAX_ANCHORS` = 24) et se déroule quand le balancement revient. Un point d'attache enseveli est retiré puis recalculé ; si un segment traverse encore le terrain après l'enroulement, la corde lâche dans le même tick. Le dessin seul écarte le trait du terrain (`clear_of_terrain`, `battle_view.rs`) : les points sont repoussés de la demi-épaisseur, contour compris, et un segment qui mord un coin le contourne ; le terrain ne peut pas passer devant la corde, le mur de grotte étant peint dans la même texture. Dans un passage plus étroit que le trait, il déborde. Le mou dessiné (`rope_points`) réduit sa flèche, jusqu'à la corde droite, pour ne pas passer dans le terrain. Elle lâche si la cellule du premier crochet disparaît ou si l'unité est ensevelie ; la mort, un recul, la téléportation, la foreuse et la fin du tour la lâchent aussi. Le recul compte aussi quand il vient du tireur : une roquette qui éclate à bout portant le décroche, parfois au tick même du tir. Après le tir, une unité encore accrochée a au moins `GRAPPLE_RETREAT_TICKS` = 600 ticks, ramenés à la retraite normale dès qu'elle lâche. Comme en `Drilling`, elle reste exposée aux liquides, au feu et au courant hors carte.
- Clone zombie (`walker.rs`) : l'arme n'a que la jauge ; le tir crée un `Walker` (un seul par tour ; une sauvegarde de plus de `MAX_WALKERS` = 4 clones est refusée) à la position du tireur, qui reste en jeu, avec les PV de départ d'une unité. Il vit de `CLONE_MIN_TICKS` = 60 à `CLONE_MAX_TICKS` = 480 ticks selon la puissance, marche dans le sens du tireur sans jamais faire demi-tour et saute après `CLONE_STUCK_TICKS` = 20 ticks sans bouger. Il suit les règles d'une unité (marches, escalade, nage, feu, noyade, courant hors carte) et explose à la fin de sa durée ou à sa mort (rayon 12, 50 dégâts, crédités au tireur). Les explosions le blessent sans émettre `UnitDamaged`. Il ne ramasse pas de caisse, ne déclenche pas de mine, n'arrête pas de projectile, ignore le poing et le Rayon X et ne compte pas parmi les unités vivantes. Le tour ne se termine pas tant qu'il marche.
- Support : l'eau, l'acide et la lave ne sont jamais un sol (`is_blocking` ne compte que statiques, poudres et corps). Une unité qui arrive sur un bassin y entre. Une unité au sol perchée sur un bord (au plus 2 des 5 colonnes sous les pieds sont un support, au moins 3 ont un liquide dessous) glisse d'une cellule toutes les 4 ticks (`SHORE_SLIP_TICKS`) vers le liquide, sauf si le joueur pousse vers la terre.
- Ensevelissement : une unité dont le rectangle est occupé par du solide se décale sans dégât vers une case libre proche (2 cellules au plus, `BURIED_NUDGE`) ; sinon elle est ensevelie (`Unit.buried_ticks`, dans l'état haché), remonte d'une cellule toutes les 4 ticks (`BURIED_RISE_TICKS`) quelle que soit la matière et perd 4 PV toutes les 20 ticks (`SUFFOCATION_DAMAGE`, `SUFFOCATION_TICKS`) seulement si au moins 23 des 45 cellules de son rectangle sont bloquantes (`SUFFOCATION_CELLS`) ; la remontée s'arrête quand le haut du rectangle atteint la ligne 0, où elle s'étouffe quel que soit le nombre de cellules bloquantes.
- Flottaison avec bouée : au moins 23 des 45 cellules de l'unité dans l'eau la font flotter ; elle remonte de 0,5 cellule par tick jusqu'à avoir 3 rangées hors de l'eau. Une perte de PV subie dans l'eau la fait couler 60 ticks (`SINK_TICKS`) ; la noyade (1 dégât par 15 ticks, `HAZARD_INTERVAL_TICKS`) ne relance pas la plongée. L'unité nage à la vitesse de marche, saute depuis la surface et tiré. Le sprite `unit_buoy` remplace tout état sauf la mort ; la bouée est portée des que l'unité est au sol dans l'eau.
- Lave et brûlure : toutes les 15 ticks, 1 à 4 cellules de lave au contact font 1 dégât, 5 à 19 cellules 3, 20 et plus 5. Lave ou feu enflamment l'unité pour 90 ticks (1 PV par 15 ticks) ; l'eau éteint. Tant qu'elle brûle ou touche de la lave, l'unité fuit : un saut (0,4 ; -1,3) toutes les 20 ticks vers la colonne sûre la plus proche (rayon 48, sol solide, pas de lave ni de feu à 3 cellules de chaque côté), la gauche à égalité ; l'entrée du joueur ou du bot est ignorée.
- Hors carte (terrain généré) : la grille déborde l'île de `SEA_MARGIN` = 160 colonnes de mer simulée de chaque côté (`Canvas::with_sea`, ajoutée après la génération de l'île : fond à 1 ligne au plus d'écart par colonne, sous-sol repris de la colonne de bord, socle continu) ; la zone jouable est `Game::play_bounds`, qui l'exclut (toute la grille en terrain dessiné). Une unité dont le centre sort de la zone jouable perd 2 PV toutes les 30 ticks et subit un courant de 1/2 cellule par tick vers elle ; le bord de grille bloque. Les bots mesurent leurs marges depuis la zone jouable. `Unit.outside_clock` est dans l'état haché. Projectiles et caisses ne sont pas concernés.
- Bots et joueurs partagent ces règles ; un bot ne finit jamais un déplacement dans l'eau profonde, la lave, l'acide ou hors carte.

## Projectiles, explosions et clusters

Les armes (`WeaponKind`, 21 types) : Roquette, Grenade, Fusil, Dynamite, Foreuse, Frappe aérienne, Bombe de sable, Bombe d'eau, Cocktail de lave, Fiole d'acide, Téléporteur, Mine, Mur de roche, Coup de poing, Grappin, Pilule temporelle, Bombe atomique, Rayon X, Clone zombie, Grenade à fragmentation, Bulle de protection. Roquette sensible au vent, grenade à mèche de 1 à 5 s qui rebondit, dynamite à mèche de `DYNAMITE_FUSE_TICKS` = 300, foreuse active au moins `DRILL_MIN_TICKS` = 600 ticks (voir ci-dessus), mine armée en `MINE_ARM_TICKS` = 120 et déclenchée à 6 cellules, frappe aérienne de 5 missiles.

Armes ajoutées en dernier (`weapon.rs`, `tuning.rs`) ; le stock est celui par défaut, par unité et par manche, et le rayon et les dégâts sont ceux de l'explosion ou du rayon.

| Arme | Visée | Portée | Rayon | Dégâts | Stock |
|---|---|---|---|---|---|
| Grappin | angle | 240 cellules (`GRAPPLE_RANGE`) | aucun | aucun | 2 |
| Pilule temporelle | aucune | sur soi | aucun | aucun | 1 |
| Bombe atomique | colonne visée | toute la carte | 48 | 150, mort en cas de coup direct | 1 |
| Rayon X | angle | jusqu'au bord de la grille (`XRAY_RANGE` = 2000) | aucun | 35 par unité traversée | 2 |
| Clone zombie | jauge | marche de 60 à 480 ticks | 12 | 50 | 1 |
| Grenade à fragmentation | angle et jauge, mèche de 1 à 5 s | lancée | 6, puis 8 éclats de rayon 5 | 30, puis 20 par éclat | 2 |
| Bulle de protection | aucune | sur soi | aucun | aucun | 1 |

- Bombe atomique : un bombardier la largue au-dessus de la colonne visée ; elle part à 1 cellule par tick (`ATOMIC_FALL_SPEED`) puis accélère avec la gravité, sans vent. Une unité dont le rectangle, élargi d'une cellule, contient l'impact meurt. L'impact laisse une poche d'acide de rayon 12 et six retombées de rayon 4, à 16, 30 et 44 colonnes de chaque côté, 24 rangées au-dessus.
- Rayon X : il traverse le terrain sans le détruire et touche toutes les unités de la ligne sauf le tireur, alliés compris, sans recul.
- Les projectiles portent leur charge (`Load`) : arme, éclat, obus de char ou balle d'hélicoptère.
- Grenade à fragmentation : les éclats partent dans huit directions fixes et ne heurtent ni matière ni unité pendant leurs 8 premiers ticks (`SHARD_GRACE_TICKS`) ; un éclat traverse ainsi jusqu'à 17 colonnes de matière.

```mermaid
sequenceDiagram
    participant J as Game
    participant W as World
    participant C as cluster.rs
    participant R as Rendu
    J->>W: explode(centre, rayon)
    W->>W: retire les cellules selon la durete
    W->>W: projette des particules de debris
    W-->>J: SimEvent::Explosion
    W->>C: analyse de la zone rayon + 24
    C->>C: quadtree, union-find, ancrage
    alt amas non ancre de 12 cellules ou moins
        C->>R: debris visuels, cellules retirees
    else amas non ancre de 13 a 160 cellules
        C->>W: FLAG_FALLING, chute comme une poudre
    else amas plus gros ou ancre
        C->>W: reste en place
    end
    C->>W: petits groupes fixes de 1 à 3 cellules rendus meubles
    J->>J: degats et reactions (GameEvent)
```

- Explosion : disque à bord irrégulier (hash), dureté par matière, débris balistiques (au plus 8192 particules), bord enflamme, poudre noire détonée. `SimEvent::Explosion` remonte au jeu pour les dégâts.
- Auteur des dégâts : `UnitDamaged` et `UnitDied` portent `by`, l'identifiant de l'unité responsable. Une explosion, un coup ou une bombe à matière écrit `Unit.last_attacker` ; la chute, la lave, l'étouffement et la mer l'utilisent ensuite. Il est effacé au début de chaque tour ; un abandon n'a pas d'auteur.
- Clusters (`tools/sf-sim/src/cluster.rs`) : après chaque explosion, les amas non ancrés de la zone souffle + `CLUSTER_REACH` (24) sont détruits s'ils font au plus `CLUSTER_DESTROY` (12) cellules (débris visuels) ou tombent s'ils en font jusqu'à `CLUSTER_FALL` (160) ; au-delà ils restent. Ancrage : bord du rectangle analyse ou cellule incassable ; un corps d'unité n'est ni solide ni ancre ; connectivité à 4 voisins sur statiques et poudres. Structure : quadtree à feuilles 8x8, chaque feuille lue par rangées de bits (matière solide, matière fixe), morceaux locaux par masque u64 dans les seules feuilles mixtes, union-find global, parcours en ordre fixe (z-order). Une cellule détachée (`Cell::FLAG_FALLING`, bit 4) garde sa matière et sa nuance et reste meuble pour toujours : au repos elle ne réveille pas sa zone, et elle retombe dès que son appui part (une glace meuble immobile fond toujours près du feu). Les débris de matière fixe se posent meubles. La génération de carte applique la même analyse à toute la carte (`World::prune_floating_clusters`).
- Petits groupes (`World::loosen_specks`) : toute composante à 4 voisins de cellules statiques fixes (hors corps), de `SPECK_SIZE` (3) cellules au plus et sans cellule incassable, devient meuble ; la poudre ne relie ni n'ancre. L'appel suit chaque analyse d'explosion (sa zone), chaque creusement de la foreuse et chaque lot de cellules retiré par un engin (rotor, chenilles, obstacle basculé ; rectangle concerné élargi de 4) et chaque réaction qui remplace une cellule statique par une matière qui ne l'est pas (carré de rayon 3).
- Avions (`flyover.rs`) voir plus bas. Les largages ne tirent aucun nombre aléatoire de plus : les sens se déduisent de l'état.

## Simulation des cellules

Cellule de 4 octets (matière, nuance 0 à 3 tirée d'un hash, durée de vie, drapeaux : bouge, horloge, tombe). 20 matières (`Material`) : Vide, Socle, Roche, Terre, Sable, Poudre noire, Bois, Glace, Eau, Huile, Lave, Acide, Feu, Fumée, Vapeur, Obsidienne, Corps, Herbe, Feuillage, Neige. Herbe, Feuillage et Neige sont du décor de carte générée, absents du panneau de dessin.

```mermaid
stateDiagram-v2
    [*] --> Endormi
    Endormi --> Eveille : modification d'une cellule du chunk ou d'un voisin
    Eveille --> Eveille : rectangle sale non vide au tick suivant
    Eveille --> Endormi : rectangle sale vide
    state Eveille {
        [*] --> Poudres
        Poudres --> Liquides
        Liquides --> Gaz
        Gaz --> Reactions
        Reactions --> [*]
    }
```

- Chunks de `CHUNK_SIZE` = 64 avec un rectangle sale courant et un pour le tick suivant ; toute modification élargit le rectangle suivant (et celui des voisins au bord). Un chunk au repos ne coûte rien, et une ligne de la grille qu'aucun rectangle ne touche est sautée sans regarder ses chunks (`is_row_awake`).
- Cellules : dans un rectangle sale, une cellule vide ou d'un solide inerte est passée sans appliquer de règle ; elle reste comptée dans `visited_cells`, qui mesure la surface balayée. Les règles de matière (qui déplace qui, qui est solide, qui est fixe) sont des masques d'un bit par matière, calculés à la compilation depuis la table `TABLE` (`material.rs`).
- Un tick : lignes du bas vers le haut, sens gauche-droite alterne ; poudres (bas puis diagonales tirées au hash, échange avec un liquide ou un gaz moins dense), liquides (bas, diagonales, écoulement horizontal), gaz (haut, durée de vie), réactions avec les voisins (feu, lave, acide, glace, poudre noire) ; une cellule qui peut encore reagir garde son chunk éveillé.
- Déterminisme : aucun état de RNG partage, seulement `hash32(x, y, tick ^ graine)` ; entiers et virgule fixe 16.16 uniquement. Invariant testé : réveiller tous les chunks à chaque tick donne exactement le même état. Somme de contrôle du monde et snapshot complet (compressé en LZ4 par le réseau) ; le natif et le wasm doivent donner les mêmes sommes (golden dans `crates/sf-game/tests/suite/mapgen.rs`, tests de déterminisme dans `sf-app`).
- Corps : avant chaque tick la silhouette des unités est tamponnée en cellules Corps (le sable s'empile sur leurs têtes), retirée après.
- Rendu : la grille expose les rectangles modifiés et écrit leurs pixels RGBA ; l'application ne téléverse que ces zones. La palette de rendu (`RenderPalette`) change par saison sans effet sur la simulation.

## Avions

Un survol (`Flyover`, `flyover.rs`) est un calcul entier sur le tick : traversée de -32 à largeur + 32 (`PLANE_MARGIN`), largeur réelle du monde, à vitesse constante en cellules par tick : `TRANSPORT_SPEED` = 3, `SUPPLY_SPEED` = 3 (ravitaillement), `STRIKE_SPEED` = 4 (frappe), `BOMBER_SPEED` = 3 (bombardier), `HAULER_SPEED` = 2 (gros porteur des engins). La durée est la distance divisée par la vitesse, arrondie au-dessus. La frappe, le bombardier, le ravitaillement et le gros porteur entrent par le bord le plus proche de la cargaison qui laisse au moins `PLANE_APPROACH_MIN` = 192 cellules d'approche, sinon par le plus éloigné (à égalité, la gauche). Un avion vide finit sa route sans retenir le tour.

```mermaid
stateDiagram-v2
    [*] --> Entree
    Entree --> Croisiere : bord de la carte
    Croisiere --> PorteOuverte : 20 ticks avant le largage
    PorteOuverte --> Largage : centre de l'avion au-delà de la cargaison
    Largage --> Glissement : objet glisse hors de la soute
    Glissement --> PorteOuverte : cargaison suivante
    Largage --> PorteFermee : 20 ticks après le dernier largage
    PorteFermee --> Sortie
    Sortie --> [*]
```

- Altitude : le cargo vole à `CARGO_TOP` + 4 pour cent de la hauteur du monde (`PLANE_ALTITUDE_PERCENT`), le jet à `JET_TOP` + 4 pour cent ; la rangée de soute est `cargo_bay_row` (haut du cargo + 18). Les constantes sans pourcentage servent aux scènes d'accueil.
- Gros porteur (`FlyoverKind::Hauler`) : avec l'option Engins (défaut Non), hors Caverne, chaque début de tour a une chance sur `VEHICLE_DROP_ODDS` = 5 d'en faire partir un, tant que les engins au sol et en route sont moins de `MAX_VEHICLES` = 3. Il vole à l'altitude du cargo et largue un char ou un hélicoptère (tirage à parts égales) sous un grand parachute. L'introduction du tour attend le largage, comme pour une caisse, qu'il remplace.
- Frappe aérienne : un chasseur lâche 5 missiles de son ventre (espaces de 6 cellules) sur la colonne visée.
- Bombardier : il vole à l'altitude du cargo et lâche une seule bombe atomique sur la colonne visée, `BOMBER_HEIGHT` = 20 rangées sous le haut de l'avion.
- Largage : une cargaison (unité, caisse, missile, engin) est lâchée au premier tick ou le centre de l'avion la dépasse, dans l'ordre du vol ; un survol termine lâche tout ce qui reste. Porte ouverte `RELEASE_OPEN_TICKS` = 20 ticks avant et après, parachute de caisse à 4 cases sous la soute (ouverture en `PARACHUTE_OPEN_TICKS` = 8). Les unités naissent en `Motion::Aboard` (ni simulées, ni blessées, ignorées par projectiles, mines et caisses) puis passent en Parachute au largage ; une fois sortie de la soute (`parachute_open`), la toile (sprite `parachute` 14x8, 4 images) est dessinée sur chaque unité et chaque caisse et se balance avec sa charge (`parachute.rs`). Les deux partagent un seul décalage (`Sway::offset`, arrondi une fois en pixels) : 3 cases de part et d'autre, la charge monte d'une demi-case aux extrêmes, période `SWAY_SECONDS` = 2,4 s comptée en ticks fractionnaires (tick + alpha d'interpolation), phase propre à chaque objet. L'image (0 centre vers la droite, 1 extrême droite, 2 centre vers la gauche, 3 extrême gauche) est commune à la toile et à `unit_fall`. Une unité tournée vers la gauche est dessinée en miroir, pas la toile : son corps échange les images 1 et 3 (`load_frame`) pour que les jambes traînent du même côté. L'amplitude (`sway_strength`) naît sur les 10 lignes qui suivent l'ouverture et s'éteint sur les 12 dernières lignes libres au-dessus d'un solide ou d'un liquide, glissée entre deux lignes pour les unités (`drawn_strength`). La dernière ligne de la toile (colonnes 3 et 10) se pose juste au-dessus du sprite, sur les mains (colonnes 0 et 7 de `unit_fall`). Une unité en parachute est aussi dessinée à sa position fractionnaire, pour une descente sans saccade. Sans animations : ni balancement ni changement d'image. L'étiquette de PV passe au-dessus de la toile ; marqueur et bulles suivent le même décalage. C'est un rendu seul, la simulation ne change pas. La phase Drop attend que toutes les unités soient au sol ; la résolution attend que les avions aient lâché leur cargaison.

## Engins

Deux engins (`crates/sf-game/src/vehicle/`, `Game.vehicles`) : le char (24x13) et l'hélicoptère (28x14), 120 PV (`VEHICLE_HP`), trois au plus. Ils sont tamponnés dans la grille comme les unités, arrêtent les projectiles et le fusil, et restent d'un tour à l'autre.

```mermaid
stateDiagram-v2
    [*] --> Parachute : largage du gros porteur
    Parachute --> Grounded : sol, ou eau sous un hélicoptère
    Parachute --> Falling : liquide
    Grounded --> Falling : appui perdu
    Falling --> Grounded : sol
    Grounded --> Flying : hélicoptère, montée d'un pilote
    Flying --> Landing : fin du vol
    Flying --> Falling : détruit en vol
    Landing --> Grounded : posé
    Grounded --> Detruit : PV à 0
    Falling --> Detruit : PV à 0, une fois posé
    Detruit --> [*] : explosion
```

- Monter et descendre : le salto (`BACKFLIP`) à `VEHICLE_REACH` = 10 cellules au plus d'un engin posé, depuis le sol ou en l'air, avant d'avoir tiré et une fois par tour. Un pilote déjà à bord est expulsé (vitesse 1,2 et -2) du côté opposé au nouveau venu. Le salto fait aussi descendre du char, une fois par tour, à côté de la coque ou au-dessus ; l'engin doit être posé.
- Char : Gauche et Droite roulent d'une cellule tous les 3 ticks, marches de 5 au plus, jamais dans l'eau. Haut et Bas pointent le canon de -10 à 70 degrés par dixièmes (0,1 par tick pendant 15 ticks, puis 1 degré ; Précis : 0,1 tous les 4 ticks). Le tir lance un obus sans vent (vitesse 9, gravité 0,03) : rayon 18, 22 dégâts, centre enflammé de rayon 6, puis retraite. Il écrase le feuillage et laisse des traces (l'herbe redevient terre). Un obstacle mince (4 cellules d'épaisseur au plus, 700 cellules et 12 colonnes au plus : bois, roche, terre, glace, obsidienne) bascule d'un quart de tour vers l'avant et retombe (`topple.rs`, `Toppled`).
- Écraser : rouler sur une unité qui n'y était pas au tick précédent lui retire 8 PV (`CRUSH_DAMAGE`) ; pendant l'action, le tir est alors consommé et la retraite dure `CRUSH_TICKS` = 360.
- Hélicoptère : monter le fait décoller et consomme le tir. L'action dure `FLIGHT_TICKS` = 900 (15 s) ; les flèches le déplacent (accélération 0,06, au plus 1,8 en largeur et 1,1 en hauteur), Feu tire vers le bas une balle toutes les 7 ticks, 60 balles (rayon 2, 5 dégâts, rien sur le pilote ni son engin), le salto termine le vol. Il redescend alors seul à 0,8 cellule par tick, écrase feuillage et bois sous lui et inflige 25 dégâts (`LANDING_DAMAGE`) à chaque unité sous lui. Un pilote resté à bord redécolle à son tour suivant dès une flèche ou un tir.
- Dégâts : explosions avec leur atténuation, poing, Rayon X, balles et mines ; noyade (2 toutes les 15 ticks à moitié immergé), lave et acide au contact (5). À 0 PV le pilote est éjecté à la place du siège et l'engin éclate (rayon 14, 30 dégâts, qui l'atteignent aussi) ; un hélicoptère en l'air éjecte son pilote aussitôt, puis tombe avant d'éclater. Un engin occupé déclenche les mines ; son pilote ramasse les caisses qu'il touche.
- État : engins, `boarded` et `left` sont dans la sauvegarde, la somme de contrôle et `is_consistent` ; la pilule temporelle les ramène donc au départ.

## Génération de carte et dessin des bots

La génération (`crates/sf-game/src/mapgen/`) n'utilise que des entiers : bruit de Perlin 1D et 2D en virgule fixe, gradients tirés de `hash32`, donc identique en natif et en wasm. Elle est appelée par `mapgen::generate`, ou par `mapgen::generate_scene` qui rend en plus l'emplacement des caisses oubliées.

```mermaid
stateDiagram-v2
    [*] --> Biome : graine
    Biome --> Relief : tempéré, désert ou glace
    Relief --> Ile : lacs, rives douces
    Ile --> Couches : mer, côte, fond marin
    Couches --> Cavernes : socle, roche, terre, peau
    Cavernes --> Plan : bassins de lave
    state Plan {
        [*] --> Salles
        Salles --> Amenagements : grandes salles
        Amenagements --> Entrees : mines, sous-terrain aménagé
        Entrees --> Liaisons : rampes, sols nivelés
        Liaisons --> Concretions : galeries reliées entre elles
        Concretions --> Pieges : stalactites, stalagmites
        Pieges --> [*] : pièges comblés
    }
    Plan --> Plan : trop de sols fermés, 4 plans au plus
    Plan --> Structures : plan le plus ouvert, poches
    Structures --> Decor : tours, escaliers, puits, plateformes, ponts
    Decor --> Clusters : herbe, arbres
    Clusters --> Caisses : prune_floating_clusters
    Caisses --> [*] : caisses oubliées
```

- Options de carte (`map_options.rs`, champ `map` de `GameSettings`) : climat (au hasard, tempéré, désert, glacé), relief (plat, vallonné, escarpé), grottes (sans, peu, partout), structures (sans, normal, beaucoup), lacs (sans, normal, beaucoup), lave (sans, au hasard, avec) et végétation (sans, normale, dense). Les valeurs par défaut suivent exactement le tirage de la graine. Une option fixe le résultat d'un tirage sans changer l'ordre des autres : la même graine garde donc la même silhouette d'une option à l'autre. Les options voyagent avec les réglages (salon, sauvegarde, manches suivantes).
- Relief : fBm à `RELIEF_OCTAVES` = 3, périodes 105 à 180 colonnes, lissage par moyenne glissante de 4 colonnes de chaque côté ; surface entre 35 et 75 pour cent de la hauteur depuis le haut ; deux colonnes voisines différent d'au plus 2 cellules hors des berges de lacs. Plat garde 25 pour cent de l'amplitude ; Escarpé la multiplie par 2,4, borne la surface entre 22 et 75 pour cent de la hauteur et limite toujours la pente à 2.
- Île : niveau de la mer à 80 pour cent de la hauteur (`SEA_PERCENT`), fond marin à 92 pour cent, mer ouverte de 6 à 9 pour cent de la largeur de chaque côté, côté de 12 pour cent de la largeur de pente 3 au plus par colonne. Trois biomes tirés par la graine : tempéré, désert, glace (couvercle de glace de 2 rangées sur la mer). Le sable n'est posé que où la surface varie d'une cellule par colonne au plus (angle de repos).
- Lacs : creuses puis remplis jusqu'au bord le plus bas, rives adoucies (pente 3 sur 14 colonnes), aucun mur de plus de 6 cellules jusqu'au bout des rives, aucun dans le désert. L'option Beaucoup en ajoute deux, désert compris. En climat glacé, la glace couvre le lac d'une rive à l'autre dès deux rangées d'eau, ce qui laisse la carte au repos.
- Cavernes (`caves.rs`) : elles remplissent toute l'île, de 8 rangées plus un soixantième de la hauteur sous la surface jusqu'au socle, et jamais près d'une eau ou d'une lave. Les galeries suivent les lignes de niveau d'un bruit 2D lu tous les 4 cellules et déformé par deux autres bruits : une boîte de 7 sur 11 cellules est creusée à chaque changement de signe. De grandes cavernes s'ouvrent là où un second bruit, de période 160, dépasse 22 pour cent. Près de 40 pour cent du sous-sol est creux, à toutes les profondeurs. Un à trois bassins de lave sur le plancher des cavernes profondes une carte sur deux. Les cavernes inutilisables sont comblées. L'option Peu passe la période des galeries à 160 et le seuil des grandes cavernes à 42 pour cent : un peu plus de 20 pour cent du sous-sol est creux. L'option Avec répartit 3 à 8 bassins de lave selon la largeur, sur trois profondeurs. Après le percement, un bassin éventré est vidé (`drain_leaks`) et le sable au-dessus d'un vide devient de la roche (`brace_sand`) : ni lave ni sable ne coulent au début de la partie.
- Grandes salles (`chambers.rs`) : salles larges à voûte irrégulière et sol à peine ondulé, chacune reliée à la surface par sa propre descente ; aucune sur les cartes de moins de 320 colonnes.
- Mines (`mines.rs`) : une mine à partir de 400 colonnes, deux à partir de 900. Un escalier descend de 14 à 30 lignes vers une galerie boisée de 36 à 100 colonnes, avec au plus une galerie secondaire au bout. A la bouche, une potence : un poteau de bois, une poutre au-dessus du passage et une poulie de roche. L'entrée se fait par le côté opposé au poteau.
- Sous-terrain aménagé (`dwelling.rs`) : une pièce de 22 à 34 colonnes doublée de roche, à plancher de bois et piliers suspendus, au pied d'un escalier marqué par un pilier à la surface. Toujours tenté sur les cartes Petite et Moyenne, trois fois sur cinq à partir de 800 colonnes ; la place manque parfois.
- Mines et sous-terrain aménagé (`excavation.rs`) sont creusés après les salles et avant les entrées et les tunnels. Ils n'entament ni salle, ni zone réservée, ni abord d'eau ou de lave ; leur coque de roche est ensuite évitée par les liaisons, le nivelage, le comblement et les concrétions.
- Entrées : des rampes à 45 degrés relient la surface aux galeries, puis les sols sont nivelés (marche de 3 au plus).
- Marcheur (`walk.rs`) : graphe des positions qu'une unité atteint depuis les entrées avec ses vrais mouvements (pas, saut, salto, escalade), calculés par `unit::fly_through`, la même physique que le jeu. Une position est sûre si une unité peut en ressortir sans dégât. Un test compare ce graphe à la physique réelle, un autre vérifie que personne ne reste piégé.
- Liaisons (`depths.rs`) : deux balayages, vers la gauche et vers la droite, cherchent le tunnel le moins cher entre deux galeries voisines : pente de 1 au plus, descente ou puits d'escalade de 14 ou 20 rangées sur 9 colonnes. Une liaison n'est gardée que si le marcheur atteint la nouvelle galerie et en revient. Six passes au plus ; une passe qui ferme plus qu'elle n'ouvre est annulée et la suivante revérifie toute la carte à chaque liaison.
- Pièges : une position atteinte dont on ne ressort pas est comblée, sans toucher aux trajets utiles. Les galeries que personne n'atteint restent creuses si une unité y tient debout (foreuse, téléporteur et explosions y mènent), sinon elles sont comblées.
- Choix du plan (`open_caves`) : salles, aménagements, entrées, liaisons et concrétions forment un plan. S'il laisse plus de 12 pour cent des sols souterrains hors d'atteinte, un autre est tiré, 4 au plus, et le plus ouvert est gardé.
- Concrétions : stalactites et stalagmites de roche dans les cavernes assez hautes, jamais en travers d'un trajet utile.
- Caisses oubliées (`crates.rs`) : une à trois positions dans les galeries de mine, le sous-terrain aménagé et les tunnels, sur un sol ferme et à 30 colonnes au moins les unes des autres. `Game::with_buried_crates` les pose avec un contenu tiré comme celui des caisses larguées, à chaque manche, quel que soit le réglage des caisses. Un client reçoit la carte de l'hôte et retrouve les positions à partir de la graine du match.
- Structures (`structures.rs`) : tours de roche (6 à 8 de large, 16 à 26 de haut, créneaux et encorbellement de bois, une sur trois en ruine), escaliers monumentaux (marches de 2 sur 2, palier, une ou deux rampes), puits (margelle, fût de 10 à 16 lignes avec de l'eau au fond, refusé près d'une grotte), plateformes et ponts de bois. Aucune ne forme une pièce fermée ; les sites mouillés sont refusés. La première structure est une tour ou un escalier. Décor (`decor.rs`) : touffes d'herbe, arbres, poches de poudre noire et d'huile (posées seulement loin des vides et liquides).
- Grottes des Deux îles (`breakthrough.rs`) : après les galeries, des passages en pente douce, percés depuis l'extérieur au moindre nombre de cellules pleines, relient les grottes fermées (6 tours au plus, à distance de l'eau et de la lave) ; ce qui reste fermé sous terre est comblé à la fin.
- Forme de la carte (`MapOptions.landform`, défaut Île) : Île, Deux îles ou Caverne ; l'option Grand pont (`great_bridge`) ne joue qu'avec Deux îles.
- Deux îles (`strait.rs`) : un détroit de 14 pour cent de la largeur, décalé de 4 pour cent au plus, avec deux côtes de 8 pour cent de chaque côté, sépare deux îles. Le Grand pont pose un tablier de bois bombé de 2 rangées, seule partie solide ; les rives sont ramenées à sa hauteur. Ses piles tous les 28 colonnes, ses deux pylônes, ses câbles et ses suspentes sont un décor (`mapgen::bridge_parts`, `MapScene::bridge`), recalculé depuis les réglages, le monde et la graine, sans collision ni hachage.
- Décor en sprites (`scene.rs`, dessiné par `scene_view.rs`) : sans collision, dessiné à l'opacité `DECOR_ALPHA` (0,6) pour le distinguer du terrain, en mélange prémultiplié : la texture du jeu reste opaque et le ciel ne transparaît pas à travers une grotte. Chaque sprite porte `tilt` en degrés (positif = sens horaire), mesuré une fois sur le sol à 3 colonnes de chaque côté et borné à 45.
- Caverne (`cavern.rs`) : une grande salle sans mer, plafond de roche entre 8 et 16 pour cent de la hauteur, 1 à 4 piliers, stalactites et stalagmites, lacs et bassins de lave selon les options. La grille ajoute `CAVERN_MARGIN` = 48 colonnes de chaque côté, murées de gros blocs de roche en assises, socle aux bords.
- Apparitions en caverne (`spawn.rs`) : au sol, au sec, hors des sommets étroits, à `DROP_MIN_SPACING` colonnes les unes des autres quand la place le permet ; chaque apparition émet `Arrived` (colonne de téléportation).
- Mer : l'élargissement de la grille (`Canvas::with_sea`, `sea_margin()` colonnes de chaque côté) s'applique après toute la génération de l'île ; entrées, galeries, tunnels, sites et caisses oubliées sont décalés d'autant.
- Clusters de fin : `prune_floating_clusters` supprime les amas flottants de 160 cellules ou moins après la génération, avec les mêmes règles que les explosions.
- Largages, caisses et habitants restent sur l'île (`spawn::land_span`).

Dessin des bots : en terrain Dessiné, les zones des bots sont tracées par `bot_zone` (`crates/sf-app/src/hotseat.rs`) avec `mapgen::smooth_profile` (fBm 1D à 3 octaves lissé sur un rayon de 4, déterministe selon la graine) : hauteur entre 30 et 60 pour cent, roche sur 40 pour cent du bas, terre au-dessus. Les colonnes partent toutes du bas, donc aucun amas flottant : le même assemblage (`assemble_world`) que les zones humaines n'a pas besoin du passage de clusters ni de bâtiments.

## Tutoriel

Une mission par arme, dans `crates/sf-game/src/tutorial/` : `weapons.rs` décrit les 21 missions en données (arme, titre, étapes, conseils, personnages, relief, blocs et mines), `mission.rs` leurs types, `course.rs` la partie jouée.

- Terrain : `mapgen::arena::build` pose le relief de la mission (quelques points reliés en ligne droite) dans l'île du générateur, avec ses couches, sa plage et sa mer, ajoute les blocs de matière (`Block`), puis laisse le monde se poser (600 ticks au plus). Carte Petite, sans vent, caisses ni mort subite, visée complète.
- Étapes : `Goal::Destroy` (toutes les cibles à terre), `Reach` (l'élève dans une zone, debout ou en train de forer), `AtLeast` (assez de cellules d'une matière dans une zone), `See` (mine posée, pilule avalée, futurs joués). `Course::marks` rend les repères à dessiner, `progress` l'avancement de l'étape, `outcome` la fin : `Won`, ou `Lost` quand l'élève meurt, se blesse là où c'est interdit, ou ne peut plus gagner.
- Tours : l'élève est le joueur 0 et ne dispose que de l'arme étudiée, en munitions infinies ; quand le jeu lui rend la roquette par défaut (après une corde), l'arme étudiée revient. Les cibles et l'instructeur n'agissent pas : leurs tours passent sans durer un tick. Seule la cible de la mission Mine marche (`Role::Walker`).
- Tests (`crates/sf-game/tests/suite/tutorial.rs`) : chaque mission a une solution jouée aux commandes, ne se gagne pas sans agir, et commence au repos.

Écran de mission (`app/mission.rs`, `mission_framing.rs`) : la caméra cadre la scène de la mission (`stage_camera.rs`, `StageCamera`), suit un tir qui en sort et se laisse déplacer à la main. Le panneau de mission (`mission_layout.rs`, `mission_panel`) porte le portrait, l'objectif, l'avancement et les étapes ; les puces de touches (`hints.rs`) suivent le dernier appareil utilisé (clavier et souris, tactile ou manette), et les boutons tactiles concernés sont signalés. `ui/tutorial.rs` dessine les repères de `Course::marks` en tirets, avec une flèche au bord de l'écran quand le repère en sort ; l'icône d'un repère passe sous sa zone plutôt que de recouvrir le panneau ou le bouton Pause tactile. La carte de fin propose la mission suivante, de rejouer ou de revenir à la liste.

Leçons : `elements.rs` décrit une leçon par élément, `lesson.rs` ses types. Un `Effect` est le but d'une tâche (au moins ou au plus tant de cellules d'une matière dans une zone, matière qui traverse une zone, cellules disparues) ; une `Task` lui ajoute son texte, la zone de dessin, les éléments proposés et le droit à l'explosif ; `Workshop` joue la scène, limite le dessin à la zone de la tâche et passe à la suivante quand le but tient 20 pas (`HOLD_TICKS`). `Workshop::marks` rend la zone de dessin et la zone du but. `app/lesson.rs` et `lesson_layout.rs` montrent la scène, le panneau et la barre d'outils. La leçon réussie, le mode libre (`Workshop::free`) rend tous les éléments, la gomme et l'explosif dans la même scène.

Page et progression : `tutorial_layout.rs` et `ui/tutorial.rs` présentent les missions par catégorie d'armes et les leçons sous l'onglet Bac à sable. `TutorialProgress` (`crates/sf-app/src/tutorial.rs`), enregistré dans les réglages, retient les armes et les éléments réussis ; `suggested` et `suggested_lesson` désignent la première mission et la première leçon non réussies, `next_after` et `next_lesson_after` celles que propose la carte de fin.

## Bots

IA du mode local et des tests d'endurance (jamais en ligne : un seul pair les calcule, le protocole ne change pas). Le bot ne produit que des `TickInput`, comme un joueur : mêmes règles, même simulation, tirage déterministe (`Rng` à graine).

### Un tour

```mermaid
stateDiagram-v2
    [*] --> Assess
    Assess --> Ride : un engin vaut mieux que les armes
    Ride --> Retreat : tir ou vol fini
    Assess --> Collect : caisse accessible
    Assess --> Reposition : déplacement prévu
    Assess --> Aim : tir depuis la position
    Collect --> Aim
    Reposition --> Aim : destination atteinte
    Aim --> Aim : prévision en cours
    Aim --> Assess : tir refusé
    Aim --> Fire : tir vérifié
    Fire --> Retreat
    Retreat --> EndTurn
    Assess --> EndTurn : aucun plan
    [*] --> TimeChoice : deux futurs joués
    TimeChoice --> [*] : futur choisi
```

- Planification (`bot_planner.rs`) : pour chaque destination atteignable, les armes disponibles sont simulées sur une copie des unités ; le budget de ticks simulés est partagé entre les destinations ; un projectile est suivi pendant `MAX_SIM_TICKS` = 240 ticks au plus. Une replanification si la position réelle s'écarte de plus de 3 cases.
- Réflexion étalée : un appel de `Bot::input` simule au plus `THINK_STEPS_PER_TICK` = 2 500 pas, plus la fin du pas de travail en cours (un lancer, une marche, une frappe). Le travail est compté, jamais chronométré : le plan est le même quelle que soit la machine ou la taille des tranches. Trois étapes se suivent et se reprennent : déplacements (`Scouting`, `bot_reach.rs`), engins (`Survey`), armes de chaque destination (`PlanJob`, dont le brouillon `Draft` garde l'arme et le lancer en cours, et `Scene` une copie des unités, mines et caisses prise au début de la destination). Le bot attend la fin du plan, et au moins `THINK_DELAY_TICKS` = 30 ticks. La tranche est multipliée par `HURRY_FACTOR` = 4 s'il reste moins de 120 ticks dans la phase ou si l'unité brûle ; au contact d'un danger, il agit dès que le plan est prêt.
- Terrain (`bot_terrain.rs`) : eau plus profonde que la tête, lave, acide, mines, bords et mer, chutes dangereuses, montée de la lave ; `Reach.safe` filtre les déplacements. Si aucun tir solide (score 12) n'existe et que l'ennemi est plus loin que la distance d'engagement, ou après 2 tours sans dégât, le bot avance. En infériorité il se couvre.
- Demi-tour impossible (`unit::can_turn`, règle partagée avec le déplacement) : unité ensevelie, en feu ou contre la lave, ou tenue par une rive qui glisse. Le planificateur ne garde que le côté actuel et propose téléporteur et grappin, même en Faible pour le téléporteur. Un demi-tour sans effet pendant 30 ticks bannit (arme, côté) et replanifie.
- Retranchement (`TUNNEL_TURNS` = 4) : après 4 tours sans dégât et sans ligne de vue, un tour sur deux, le bot creuse à la foreuse vers l'ennemi le plus proche, même en Faible. Il contourne lave, acide, feu et eau, et s'arrête à 24 cellules. Sans cela, des bots enfermés dans des grottes éloignées ne finissaient jamais la manche.
- Charge ou corde héritée (bot neuf) : la charge est annulée, la corde lâchée.
- Retraite : trajectoires en vol, bombe atomique larguée et clones sont prévus ; le bot s'en écarte.

### Engins (`bot_pilot.rs`)

Les bots Moyen et Fort comparent le meilleur plan d'arme au tir du char et au vol de l'hélicoptère (score du même barème, sa propre coque comptée double) ; l'engin n'est pris que s'il est strictement meilleur et jamais un engin conduit par un allié. L'engin doit être à 60 colonnes de marche au plus (`VEHICLE_WALK_COLUMNS`). Au char, le bot cherche l'angle au degré puis au dixième, par les mêmes tranches de travail, et ne déplace pas le char ; en vol, il passe au-dessus des ennemis et rentre se poser avant la fin (marge `RETURN_MARGIN_TICKS` = 150). Ils descendent quand aucun tir ne vaut et que la sortie est sûre. Faible ignore les engins et descend de celui où il se trouve.

La Bulle de protection (score 30) n'est proposée, à partir de Moyen, qu'à une unité de 45 PV au plus ou vue par au moins 2 ennemis ; les plans ne comptent pas les cibles sous bulle.

### Personnalités (`bot_persona.rs`)

Tirées au siège (`Personality::for_seat`), indépendantes du niveau. Chacune a des goûts d'armes (60 à 160 %) et les traits suivants.

| Trait | Fonceur | Prudent | Artilleur | Farceur | Rancunier |
| --- | --- | --- | --- | --- | --- |
| Seuil de santé basse (%) | 10 | 45 | 25 | 25 | 20 |
| Distance d'engagement (cellules) | 60 | 170 | 120 | 110 | 110 |
| Poids du danger (%) | 60 | 150 | 100 | 90 | 90 |
| Caprice (%) | 15 | 10 | 10 | 60 | 15 |
| Patience avant la bombe atomique (tours par joueur) | 1 | 5 | 3 | 2 | 4 |
| Rancune (%) | 20 | 10 | 10 | 10 | 60 |
| Couverture recherchée | 0 | 20 | 0 | 0 | 0 |

### Mémoire et adaptation aux adversaires (`bot_memory.rs`)

Chaque bot observe les événements de la manche, que les adversaires soient humains ou non ; pendant la pilule temporelle, chaque futur est relevé à part et seul celui choisi est retenu.

- Cible : à partir de deux camps ennemis, la priorité part de 100, monte avec la part des dégâts qu'un joueur a infligés au bot (selon la rancune) et de 20 pour le plus gros frappeur, bornée entre 60 et 200.
- Posture, après 3 tirs des adversaires encore en vie : surtout des tirs tendus (fusil, rayon X, roquette), il se cache de la vue ; surtout des tirs en cloche, il cherche un toit ; au moins 40 % de corps à corps, il garde ses distances.
- Repéré (touché, ou explosion à moins de 20 cellules pendant le tour adverse) : rester sur place coûte 15 points.

### Lassitude et caprice

- Chaque emploi d'une arme parmi les 4 derniers tirs retire 18 % à son score (9 % en Fort). Sont exclus : grappin, téléporteur, foreuse, mur, pilule, et un tir qui tue.
- Caprice : selon la personnalité, le bot prend le meilleur plan d'une autre arme au hasard, sauf s'il peut tuer, s'il est en repli ou si la lave monte.
- Les armes limitées coûtent des points (`thrift`) : rayon X 34, bombe atomique 25, frappe aérienne 8.

### Sûreté du tir et prévision

Deux filtres successifs.

1. Planificateur et `shot_is_safe` (`bot_planner.rs`), géométriques : pas de mort dans son camp, pas de dégât à son camp sans dégât à l'adversaire, pas d'explosion à moins de rayon + 2 cellules d'un coéquipier ou de soi (bombe atomique : 22, et aucune retombée prévue ; lave et acide : 40 ; sable et eau : 6). Revérifié si l'unité bouge avant le tir, et avant chaque tir d'une salve (fusil) : si des débris gênent, le bot attend 30 ticks au plus (`SALVO_PATIENCE_TICKS`), puis termine le tour, ou replanifie si la salve n'a pas commencé.
2. Prévision (`bot_forecast.rs`), pour les armes à effet de zone et le fusil : le tir puis la retraite sont joués sur une copie de `Game`, avec brûlure, acide, lave, chutes, éclats sur le terrain détruit et retombées, puis comparés au tour passé. Refus si le tir tue, ou laisse 2 PV ou moins, une unité de son camp qui s'en sortirait mieux sans lui. Une unité condamnée peut tirer, pas s'achever. La bombe atomique ne doit coûter aucun PV à son camp.

La prévision est étalée : 40 ticks simulés au plus par appel, moins quand la matière bouge (un tick simulé compte double dès 4 000 cellules visitées, `CELLS_PER_FORECAST_STEP`), pendant une copie de la partie ou la recherche d'une fuite ; tir retardé de 30 ticks. Dans le premier futur de la pilule, elle s'arrête à la fin du tour sans rejouer le retour en arrière ; si elle n'a pas fini, elle repart avec 60, 120 puis 150 ticks tant que le temps d'action le permet, sinon le tir est refusé. Un tir refusé est banni (arme et côté), le planificateur cherche autre chose, et le bot replanifie sans se déplacer, 4 fois au plus, puis passe. Si l'unité est retournée pendant la charge, la charge est annulée.

### Armes spéciales

| Arme | Usage |
| --- | --- |
| Rayon X | vise à travers le terrain, jamais à travers son camp |
| Bombe atomique | colonnes autour d'un ennemi, jamais pendant l'ouverture, hors des retombées |
| Frappe aérienne | missiles simulés avec le vent |
| Grenade à fragmentation | éclats comptés autour de l'impact |
| Clone zombie | chemin du clone simulé, puissance choisie pour éclater près d'un ennemi |
| Dynamite | seulement si une retraite sûre existe |
| Mine | ennemi proche, ou piège sur le chemin d'un ennemi qui approche |
| Mur de roche | couvert face à un ennemi visible, surtout si blessé |
| Lave, acide, sable, eau | score selon les ennemis touchés, loin de son camp |
| Téléporteur, grappin | unité coincée, en danger, ou dernière chance devant la lave ; le grappin sert aussi à avancer |
| Foreuse | unité coincée ; abri si blessée ou repérée (sauf tir qui tue), sans issue face à un danger, ou sans chemin pour avancer ; 3 tours de repos après un abri, pas de reprise si le forage n'a pas avancé ; tunnel vers l'ennemi en cas de retranchement |
| Pilule temporelle | une chance sur 3, après 2 tours, sur un tir solide qui ne tue pas ; les deux futurs sont comparés (victoire, survie, PV pondérés) |

### Niveaux

| | Faible | Moyen | Fort |
| --- | --- | --- | --- |
| Ticks simulés par plan | 20 000 | 60 000 | 150 000 |
| Destinations | 2, marches courtes | 5 | 16 |
| Choix parmi les meilleurs plans | 6 | 3 | 1 |
| Bruit de visée (degrés) | 10 | 3 | 0 |
| Bruit de puissance (%) | 15 | 0 | 0 |
| Vent | ignoré une fois sur deux | connu | connu |
| Armes écartées | mine, foreuse sauf retranchement, pilule, bulle ; téléporteur sauf lave montante ; grappin sauf dernière chance | aucune | aucune |
| Divers | retraite simple | | prime à la hauteur |

### Réactions

Les répliques des personnages (`crates/sf-app/src/reactions.rs`) dépendent du camp de l'auteur (ennemi, coéquipier, soi-même, spectateur d'un autre camp) et de la personnalité ; elles sont purement visuelles.

### Limites connues

- Mine, Mur de roche et Poing sont rarement choisis : la mine (score 2 près d'un ennemi) et le mur (score 4) passent après presque tout tir qui blesse.
- Le planificateur et `shot_is_safe` n'appliquent pas la règle de survie de la prévision.
- Une unité en feu qui ne peut pas sortir du feu peut mourir pendant qu'elle vise, alors que passer le tour aussitôt l'aurait sauvée.
- Le bot peut déclencher une mine ennemie qui tue son propriétaire ; ce n'est pas compté comme un tir contre son camp.
- En Faible, avec la mort subite désactivée, deux unités séparées par de l'eau ou de la lave peuvent ne jamais conclure.

## Réseau et session

Modèle : lockstep déterministe, en étoile autour de l'hôte. Une partie est un journal : une suite de battements que chaque machine rejoue à l'identique. Un seul joueur l'écrit à la fois : le joueur actif, qui voit donc ses commandes sans délai, ou l'hôte quand personne n'a la main. L'hôte relaie le journal à tous et le reprend si celui qui écrit ne répond plus. La grille n'est jamais envoyée pendant le jeu. Version de protocole `PROTOCOL_VERSION` = 16 (premier champ de `Hello`), refusée si elle diffère ; toute nouvelle variante de `Message` s'ajoute à la fin.

```mermaid
sequenceDiagram
    participant C as Client
    participant S as Signalisation PeerJS
    participant H as Hote
    H->>S: enregistrement sandfight-v1-CODE, HEARTBEAT 5 s
    C->>S: OFFER (SDP complete, metadonnees)
    S->>H: OFFER
    H->>S: ANSWER
    S->>C: ANSWER
    Note over C,H: voie fiable et ordonnee
    C->>H: Hello (version, nom, apparence)
    H->>C: Welcome ou Reject
    H->>C: LobbyState
    alt terrain Dessine
        H->>C: StartBuild
        C->>H: ZoneSubmit (RLE)
        H->>C: MatchStart (carte, graine)
    else terrain Genere
        H->>C: MatchStart (graine)
    end
    Note over C,H: voie rapide, ni ordre ni renvoi
    loop 20 fois par seconde pour qui a du nouveau
        C->>H: Report (accuse, battements non confirmes, somme de controle)
        H->>C: Report (accuse, battements non confirmes)
    end
    H->>C: Resync (difference avec la carte, voie fiable) si ecart
```

- Un salon par internet a 8 places (4 en Bluetooth) et se lance dès 2 joueurs ; les réglages, engins et forme de carte compris, voyagent dans `GameSettings` avec le `LobbyState`, sans message nouveau.
- Code de salon : 6 caractères parmi `ABCDEFGHJKLMNPQRSTUVWXYZ23456789`. Identifiant PeerJS de l'hôte `sandfight-v1-<CODE>`, d'un joueur `sandfight-v1-<CODE>-<8 hex>`. Liens : `sf://join/CODE`, `sf://join/CODE?s=hote:port`, `https://<site>/play#join=CODE` ou le code seul.
- Signalisation : le service public 0.peerjs.com valide strictement le format (OFFER et ANSWER, SDP réelle, données du jeu dans `metadata`, ICE sans trickle), n'a aucune file (offre vers un hôte absent : EXPIRE immédiat), limite les trames à 20000 octets et bannit après environ 180 connexions en 10 minutes (reconnexion avec attente exponentielle de 1 s à 60 s, arrêt sur HTTP 429). `sf-signal` reproduit ce comportement pour les tests et l'auto-hébergement. Détails mesures : `docs/research/webrtc.md`.
- WebRTC : natif `webrtc` 0.21.3 dans un thread réseau avec runtime tokio ; web : `sf_net.js` ; même API d'événements dans `sf-net`. Deux canaux de données négociés : le fiable (id 0, ordonné ; messages fragmentés à 16 Kio, grands contenus compressés en LZ4) pour le salon, le départ, la discussion et les réparations ; le rapide (id 1, sans ordre ni renvoi, un message par paquet) pour le journal. La fermeture de l'un ferme le pair. STUN publics, TURN optionnel configure par l'hôte.
- Journal (`journal.rs`) : un battement (`Beat`) est un tick de jeu avec son entrée (`Step`), le retrait des unités d'un joueur parti (`Forfeit`) ou le nom de celui qui écrit la suite (`Lead`). Un `Report` porte tout ce que l'autre n'a pas encore confirmé, les battements identiques regroupés, dans 1000 octets au plus. Un paquet perdu ne retient donc rien : le suivant, 45 ms plus tard, contient ce qu'il portait. Un battement déjà connu est ignoré ; un battement différent au même rang est un conflit.
- Qui écrit (`timeline.rs`) : quand le tour change, celui qui écrit ajoute une avance de ticks vides puis `Lead`. Le suivant reçoit la main pendant que tous jouent cette avance, si bien que personne n'attend ; elle vaut 15 ticks la première fois, puis la durée du dernier passage plus 2, 36 au plus. L'entrée d'un battement ne compte que si son auteur est le joueur actif.
- Garde de l'hôte (`host.rs`, `link.rs`) : il reprend l'écriture aussitôt si celui qui écrit est muet depuis 2 s, après 150 ticks s'il parle encore mais n'écrit rien, s'il garde la main plus de 60 ticks après son tour, ou si le tour a pris plus de 900 ticks (15 s) de retard en tout. Dans ces trois derniers cas il ne la lui rend pas avant 10 s, même après une réparation ; dans le dernier, il finit le tour lui-même, sans commande : un tour ne s'étire pas, même si le joueur rend la main puis la reprend. Il ne la donne qu'à un joueur entendu depuis moins de 500 ms, avec au plus 60 ticks de retard. Coupé, le joueur actif continue seul 120 battements au plus.
- Cadence (`pace.rs`) : une machine qui n'écrit pas joue un tick par image et garde en réserve ce que la connexion a de variable, mesuré sur les 4 dernières secondes ; elle rend le surplus peu à peu. Au-delà de 60 battements de retard elle en joue jusqu'à 8 par image.
- Rythme des envois (`link.rs`) : toutes les 45 ms tant qu'il reste des battements à confirmer, un accusé sous 150 ms, un signe de vie par seconde sinon. À un pair muet depuis 900 ms (`QUIET_AFTER_MS`), un seul petit message toutes les 150 ms, avec le premier groupe de battements qu'il n'a pas confirmé. Les deux voies partagent en effet une seule fenêtre d'envoi, que SCTP réduit à un paquet après une seconde sans accusé : des messages complets la rempliraient, et plus rien ne partirait avant l'échéance suivante (1, 3, 7 puis 15 s après le début de la coupure), même une fois la connexion revenue. Avec ce petit message, la partie reprend dès que la connexion revient. C'est la pile native (`rtc-sctp`) qui attend ainsi ; entre deux Chrome, la partie repartait déjà en moins de 0,2 s.
- Réparation (`delta.rs`) : chaque client joint à ses messages sa somme de contrôle, prise tous les `CHECKSUM_INTERVAL` = 60 ticks. L'hôte n'en tient compte que s'il a reçu tout ce que ce client a joué : sinon il a pu remplacer la suite, et comparerait deux parties différentes. Un écart, un conflit ou un retard de plus de 900 battements (un client long à recevoir ou à construire sa carte, par exemple) déclenche un `Resync`, un par seconde et par joueur au plus : l'état de la partie, écrit comme une différence avec la carte de la manche que les deux machines connaissent déjà (la graine ou la carte dessinée). Après une somme fausse, il part en entier : la carte du client peut être en cause. Une coupure plus courte se répare sans lui, le client rejoue le journal.
- Attente affichée : après 30 ticks sans rien à jouer, `waiting_for` nomme le joueur attendu et le jeu affiche "Attente de <nom>" en haut de l'écran (`waiting_view.rs`). Un client qui n'entend plus l'hôte pendant 15 s (`HOST_SILENCE_MS`) quitte la partie. Une machine qui dormait (téléphone verrouillé, processus gelé) ne compte que pour une seconde sa propre absence : au réveil, elle relève ses messages avant de juger les autres.
- Après un `Resync`, ou un changement de futur reçu en pause, le client concerné reconstruit son affichage. Menu ouvert, une machine continue de jouer et d'écrire des entrées vides (`tick_idle`).
- Terrain Généré en ligne : ni `StartBuild`, ni `ZoneSubmit`, ni carte dans `MatchStart` ; chaque machine construit le terrain depuis les réglages du dernier `LobbyState` et la graine, et régénère pareil les manches suivantes.
- Autres messages : `Ping`, `Pong`, `Chat` (messages rapides : seuls les huit textes connus sont affiches), `SetSkin`, `Departed`, `Leave`. Départ d'un joueur : l'hôte l'annonce (`Departed`) et celui qui écrit retire ses unités par un battement `Forfeit`, à nouveau à chaque manche suivante ; départ de l'hôte : fin de partie.
- Versions : `PROTOCOL_VERSION` (16) pour les pairs, `SAVE_VERSION` (12) pour les sauvegardes et snapshots de resynchronisation entre pairs de même version. Le hachage d'état inclut unités, survols, saisons, foreuse, corde, clones, engins, bulles, séparation temporelle, `outside_clock`, `last_attacker`, `buried_ticks` et l'inventaire de chaque unité ; les apparences (couleur, couvre-chef, visière, tenue, parachute, 5 octets), réactions, décor et météo sont hors hachage.

### Réseau d'essai

Deux réseaux rejouent une mauvaise connexion sans quitter la machine. Ils partagent la même description d'un lien, `LinkProfile` (`crates/sf-net/src/conditions.rs`) :

| Champ | Effet |
|---|---|
| `latency_ms`, `jitter_ms` | retard fixe dans chaque sens, plus un retard tiré entre 0 et la gigue, sans changer l'ordre des paquets |
| `loss`, `burst` | part des paquets perdus ; avec `burst`, les pertes viennent par rafales de cette longueur moyenne |
| `reorder` | part des paquets retenus au moins 20 ms, donc dépassés par les suivants |
| `duplicate` | part des paquets livrés une seconde fois, 1 ms après |
| `bytes_per_second` | débit du lien ; au-delà de 500 ms d'attente, le paquet est perdu |

Chaque sens d'un lien a son propre tirage, dérivé d'une graine : un essai se rejoue à l'identique. `cut()` coupe un lien.

- **Réseau en mémoire** (`memory.rs`, `sctp.rs`) : temps virtuel avancé par `advance`, donc une minute de partie en une fraction de seconde. Les messages passent par un modèle de SCTP, le protocole qui porte les DataChannel de WebRTC : paquets de 1191 octets, accusés regroupés jusqu'à 200 ms, renvoi immédiat après trois accusés qui signalent le même trou, sinon à l'expiration d'un minuteur d'au moins 1 s qui double à chaque échec (60 s au plus), fenêtre de départ de 4380 octets. Une perte retient donc tous les messages suivants de la voie fiable, comme sur la vraie connexion. La voie rapide (`fast_lane.rs`) subit les mêmes pertes sans jamais renvoyer, et partage la fenêtre et le minuteur de la voie fiable, comme dans WebRTC : pendant une coupure, elle se bloque aussi. Ses accusés comptent dans les paquets. Les tests s'en servent aussi.
- **Relais UDP** (`rtc/relay.rs`, feature `relay`, jamais dans le jeu) : deux prises locales par client entre les vraies piles WebRTC de l'hôte et du client. Il remplace l'adresse des candidats dans les SDP échangées, applique les mêmes conditions à chaque datagramme et compte paquets et octets (en-têtes IP et UDP compris). Il sert à vérifier que le modèle en mémoire dit vrai. Il ajoute environ 1 ms par sens, et les paquets que le système jette quand son tampon déborde n'apparaissent pas dans ses pertes.

**Salon simulé** (`crates/sf-app/src/dev/room.rs`, builds de débogage et feature `profile`) : le jeu lui-même en ligne, à travers le réseau en mémoire, contre trois joueurs tenus par des bots qui ont chacun leur propre partie. Le panneau (`room_view.rs`) a un onglet par lien vers l'hôte ; "Moi" est celui du joueur local. Il règle latence, gigue, perte et rafale, coupe ou rétablit un joueur, et affiche l'aller-retour, le retard en images sur la machine la plus avancée et le débit. `cargo xtask profile record --net <réseau>` enregistre la même partie sans personne au clavier.

`cargo xtask net-stress` joue la même partie (un hôte, trois clients, une entrée datée toutes les 10 images) sous huit conditions (`tools/sf-session/src/stress.rs`) et affiche délais, blocages, retards et débit ; `--real` ajoute la vraie pile, reliée par un relais UDP qui retarde et perd les paquets, et l'écart du modèle. Ce relais et ses joueurs n'utilisent que la boucle locale (`NativeBackend::loopback`) : avec une prise par interface, les règles de Docker ou d'un VPN feraient échouer la connexion. Chaque essai laisse aussi un enregistrement `.sfprof` par profil, à ouvrir avec `cargo xtask profile view`.

| Profil | Conditions des trois liens |
|---|---|
| `local` | aucune perturbation |
| `bon` | 50 ms, gigue de 10 ms |
| `moyen` | comme `bon`, avec 2 % de pertes |
| `mauvais` | 150 ms, gigue de 20 ms, 5 % de pertes |
| `un-lent` | deux liens `bon`, un lien `mauvais` |
| `rafales` | comme `moyen`, les pertes venant par rafales de 5 paquets |
| `coupure` | `bon`, un client coupé 3 s en pleine partie |
| `arrivee` | `bon`, un client coupé pendant les 5 premières secondes |

Trois contrôles gardent ce que le banc a montré :

- les tests `stress` de `sf-session` rejouent les huit profils : aucun délai pour le joueur actif, 5 % de blocage au plus, 150 paquets par seconde au plus, aucun écart. `net-stress` échoue aussi quand un joueur reste bloqué une seconde de plus que sa coupure ;
- les tests `chaos` jouent des parties entières avec des liens, des coupures, des pauses et des départs tirés au sort : l'hôte n'attend jamais plus de 2,5 s, et toutes les machines sont au même état 5 s au plus après la dernière perturbation ;
- `bun run test:online` dans `web/` joue une partie entre deux navigateurs, seule vérification de `rtc/web.rs` et de `sf_net.js`. Playwright tient la place du serveur de signalisation ; le script lit les messages des deux canaux, leur nombre, leur taille et l'avance de chaque machine, et arrête l'hôte 3 s pour voir la partie repartir.

## Jeu à proximité (Bluetooth)

Sans accès en ligne, "En ligne" passe par le Bluetooth Low Energy. La session (`sf-session`) ne change pas : `NearbyTransport` (`crates/sf-net/src/nearby/`) implémente le même trait `Transport` que WebRTC. Il n'y a ni code, ni lien, ni serveur.

### Quand le mode apparaît

`AccessWatch` (`crates/sf-app/src/access.rs`) pose deux questions depuis un fil à part : le serveur de signalisation répond-il en TCP, et l'appareil sait-il faire du Bluetooth. Dans le navigateur, sans fil : `navigator.onLine`, et `getAvailability` de Web Bluetooth, dont la réponse est prise dès qu'elle arrive et suivie par `availabilitychanged`.

| Serveur | Bluetooth | Accès | Sous-menu Jouer |
|---|---|---|---|
| pas encore connu | indifférent | internet | En ligne affiché |
| joignable | indifférent | internet | En ligne affiché |
| injoignable | présent | Bluetooth | En ligne affiché |
| injoignable | absent ou inconnu | rien | En ligne masqué |

- Injoignable : deux échecs de suite, à 1 s d'écart ; une réponse attendue plus de 5 s compte comme un échec. La question est reposée toutes les 60 s quand le serveur répond, toutes les 10 s sinon, et à l'entrée dans le sous-menu Jouer si la dernière a plus de 5 s.
- Les sondes ne tournent que dans le menu principal, le sous-menu Jouer et le sous-menu En ligne : un salon ou une partie garde son mode quand le réseau revient ou tombe.
- Bluetooth présent : sous Linux, un adaptateur visible par D-Bus ; sous Windows, Low Energy et rôle périphérique ; sur macOS et iOS, autorisation ni refusée ni restreinte (le simulateur iOS n'en a pas) ; sur Android, Low Energy et annonce (un adaptateur éteint ne masque pas le bouton). La question n'allume rien et ne demande aucune permission.
- Navigateur : invité seulement, Web Bluetooth n'a pas de rôle hôte. Présent avec les navigateurs Chromium (Chrome, Edge) dont l'adaptateur est disponible ; ailleurs, En ligne disparaît hors ligne. L'hôte, la recherche et `MemoryRadios` ne sont pas dans le wasm.

### Rôles GATT

L'hôte est périphérique (serveur GATT, il s'annonce avec l'UUID du service), l'invité est central (il cherche, se connecte). Les UUID sont `5af1dNNN-7c2e-4b6a-9d3e-2f0c8a51b601`.

| NNN | Caractéristique | Accès | Contenu |
|---|---|---|---|
| `000` | service | annoncé | |
| `001` | carte | lecture | un octet de version (`NEARBY_VERSION` = 1) puis le nom de l'hôte, 21 octets UTF-8 au plus |
| `002` | place | lecture | numéro de 0 à 2, ou 255 si le salon est plein ou fermé |
| `003` | montée | écriture sans réponse | trames de l'invité |
| `010`, `011`, `012` | descentes | notification | trames de l'hôte, une descente par place |

- La recherche lit la carte de chaque hôte par une connexion brève, puis se déconnecte. Une partie disparaît de la liste 12 s après sa dernière annonce ; une autre version est grisée avec "Version différente".
- Rejoindre : connexion, lecture de la place, abonnement à la descente de cette place. La lecture de la place réserve celle-ci chez l'hôte. La taille utile des trames est la plus longue écriture de la liaison moins 2, entre 20 et 512 octets.
- La liaison n'est pas chiffrée : le système n'ouvre aucune fenêtre d'association, et l'appareillage est le choix d'une partie dans la liste. N'importe quel appareil à portée peut donc lire la carte ou prendre une place.
- Une fois la partie lancée, l'hôte cesse de s'annoncer ; les liaisons restent.

### Trames et retransmission

La radio peut perdre et désordonner des trames. `NearbyTransport` reconstruit les deux voies du trait `Transport` :

| Trame | Rôle |
|---|---|
| `Knock`, `Open`, `Refuse` | l'invité frappe toutes les 500 ms jusqu'à la réponse ; `Knock` et `Open` annoncent version et taille utile et sont complétées par des zéros jusqu'à cette taille ; une autre version est refusée |
| `Data` | morceau de la voie fiable : rang sur 16 bits et accusé |
| `Ack` | rang attendu et masque des 32 suivants déjà reçus |
| `Fast` | fragment de la voie rapide : ni accusé ni renvoi, seul le message le plus récent est reconstitué |
| `Bye` | départ |

- Taille des trames : celle qu'annonce une radio n'est qu'un essai, car chaque sens peut perdre ou tronquer une trame plus longue. L'invité frappe deux fois à la taille annoncée, puis descend à 244, 182, 100 et 20 octets (deux fois chacune) et reste à la dernière. Une `Knock` ou une `Open` dont la longueur diffère de la taille annoncée est ignorée. L'hôte répond `Open` à la plus petite taille reçue ; l'invité retient le minimum de sa taille courante et de celle d'`Open`.
- Confirmation : l'invité envoie un `Ack` dès l'`Open`. L'hôte ne l'annonce connecté qu'à sa première trame `Ack`, `Data` ou `Fast`, sans quoi la voie fiable pourrait renvoyer sans fin des trames trop longues. Une `Knock` tardive reçoit encore `Open` sans rien changer.
- Voie fiable : messages précédés de leur longueur (8 Mio au plus), 16 morceaux en vol, renvoi après 300 ms puis délai doublé jusqu'à 2 s, renvoi immédiat d'un trou quand trois morceaux plus loin sont accusés.
- Un accusé part sous 20 ms, un signe de vie après 1 s sans envoi. Un pair muet 10 s est retiré ; l'invité abandonne après 20 s sans réponse.
- Une trame illisible ou tronquée est ignorée.

### Radios

Le contrat `Radio` (`radio.rs`) tient en des commandes (héberger, chercher, connecter, envoyer, fermer) et des événements (trouvé, ouvert, trame, plein, fermé, échec). `MemoryRadios` le simule en temps virtuel pour les tests, avec perte, latence et coupure.

- Linux, Windows, macOS, iOS : `sf-bluetooth`, dans un fil avec son runtime tokio. L'invité passe par `bluest` ; l'hôte par `bluer` (BlueZ), `windows` ou CoreBluetooth.
- Android : `Bluetooth.kt`, dont un `HandlerThread` possède tout l'état. `platform/android_radio.rs` l'appelle par JNI sur l'activité (`radioSupported`, `radioExecute`, `radioPoll`) ; commandes et événements voyagent en octets (`radio_bytes.rs`, mêmes vecteurs vérifiés en Rust et en Kotlin). La première demande d'héberger ou de chercher obtient les permissions puis propose d'activer le Bluetooth, et reprend après accord. Une connexion jamais établie est retentée deux fois.
- Navigateur : `WebRadio` (`platform/web_radio.rs`) et `$SFRADIO` dans `sf_net.js`, avec les mêmes octets qu'Android ; seules `Connect`, `Send` et `Close` ont un effet. Connexion en 12 s au plus, deux reprises à 600 ms, lecture de la place puis abonnement ; taille annoncée 512, que `NearbyTransport` mesure. Les envois passent un à un par `writeValueWithoutResponse`, 64 trames en file au plus, un envoi refusé est une trame perdue. À la fermeture, la file se vide 500 ms au plus, puis 100 ms avant la déconnexion.
- Jusqu'à Android 11, la recherche exige la localisation du système ("Activez la localisation" sinon).
- Un Bluetooth éteint ou une permission refusée mènent à l'écran Erreur avec le motif.

### Écrans

- Sous-menu En ligne, titré "Bluetooth", avec le champ du nom du joueur ; Héberger ouvre un salon de 4 places titré "Visible à proximité", sans code ni lien à copier.
- Rejoindre ouvre la liste "À proximité" ; choisir une partie mène au salon.
- Navigateur : le sous-menu n'a pas Héberger. Rejoindre ouvre la fenêtre de choix du navigateur (`requestDevice`) au lieu de la liste, sous l'activation du clic (à la manette elle peut manquer : écran Erreur). Choisir mène au salon, fermer la fenêtre ne change rien ; pendant qu'elle est ouverte, un second appui est sans effet et l'accès reste figé ; quitter le sous-menu oublie le choix.

### Limites connues

- 4 joueurs au plus (`MAX_NEARBY_PLAYERS`, un hôte et 3 invités).
- Les radios réelles n'ont pas été essayées entre deux appareils ; les tests passent par `MemoryRadios`.

## Rendu

L'ordre de dessin d'une image de combat :

```mermaid
flowchart TD
    A["Cible du monde : fond uni"] --> B["Ciel en 4 bandes, îles lointaines, mer lointaine (cartes dessinées)"]
    B --> C["Nuages, oiseaux, flotteurs, météo (décor)"]
    C --> F["Texture du monde : cellules, paroi de grotte, eau"]
    F --> G["Décor riche : fleurs, buissons, roseaux"]
    G --> H["Écran : unités, projectiles, avions, effets, particules"]
    H --> I["Bouffées de nuage devant les avions"]
    I --> J["HUD, bulles, bandeau de saison, pavé tactile"]
    J --> K["Voile de transition"]
```

- Armes en main (`held.rs`) : pendant l'introduction, l'action et la retraite, l'unité active tient son arme (`held_*`, trois images : repos, prête, tir) selon sa prise (épaule, deux mains, lancer, pose, télécommande, appareil, poing, foreuse) ; le bras, la couleur de manche de la tenue, l'angle de visée, la jauge (bras en arrière), le recul et la sortie de l'arme sont animés, le corps prenant `unit_hold`, `unit_throw` ou `unit_crouch`. L'arme choisie passe par les entrées du tick : les autres joueurs la voient. Rien n'est haché ni envoyé.
- Aide à la visée (`aim_guide.rs`) : pendant l'action du joueur local à pied ou en char, une ligne pointillée suit le réglage Visée (`AimGuideCache`, recalculée seulement si la visée change). Le mur de roche la remplace, quel que soit ce réglage, par un aperçu des cellules exactes que `build_wall` poserait à cet instant (`wall_preview` dans `sf-game`, même fonction ; les cellules `Body` comptent comme vides, `build_wall` passant après `clear_bodies`), dessinées dans la couleur de la roche à venir avec l'opacité `WALL_PREVIEW_ALPHA` = 180 sur 255 (`WallPreviewCache`, recalculé au plus une fois par tick). Le réticule, qui en cacherait une partie, n'est pas dessiné tant que l'aperçu est affiché (`shows_crosshair`). Rien ne s'affiche sans munition, en engin, ni pour un bot ou un adversaire en ligne.
- Densité double : les sprites `card_*`, `weapon_*`, `proj_*` et `held_*` ont deux pixels par case, à la même taille à l'écran (`SpriteId::density`, voir docs/ASSETS.md).
- Engins et effets (`vehicle_view.rs`, `effects.rs`) : char incliné selon le sol (25 degrés au plus), hélicoptère selon sa vitesse (12 degrés), recul du canon, casque du pilote, fumée sous 40 PV, téléportations de la caverne et bulle de protection ondulante. Les dégâts subis s'affichent en nombres flottants (`-N`, 1,5 s), cumulés par cible sur 0,6 s, mis en évidence à partir de 40.
- Page de textures (`sprite_atlas.rs`) : sprites, icônes, lettres et le pixel blanc des rectangles sont dans une seule texture de 2048x512, donc raylib les envoie dans le même lot. `Shelves` range chaque image sur une étagère de sa hauteur, entourée d'une copie de ses bords ; un changement de saison ou d'apparence réécrit les images à leur place (`store`). Seules la texture du monde et les cibles de rendu restent à part. Ce qui coupe un lot : changer de texture, de mélange, de shader ou de cible, et passer de rectangles à des lignes. D'où `draw_segment` (`gfx.rs`), qui trace un trait épais en deux triangles, et un mélange additif ouvert seulement quand une lumière brille.
- Échantillonnage net (`sharp_shader.rs`) : sur le web et les mobiles, un shader en `highp` remplace celui de raylib, en `mediump` : sur une puce à demi-précision, celui-ci ne désigne plus un texel exact dans une page aussi large. Toute fin de mode shader remet celui de raylib : la faire suivre de `sharp_shader.apply()`.
- Texture du monde (`gfx.rs`, `GridView`) : une texture de la taille de la grille (filtre point), mise à jour par rectangles sales (mise à jour à 30 Hz en Économie, tampon `DirtyBuffer`), cible de rendu qui couvre l'écran. Paroi de grotte : les cellules vides sous la ligne de ciel de leur colonne sont écrites en roche sombre (Rock à 40 pour cent) au moment de l'envoi. La ligne de ciel est le haut de la première suite verticale de `SKYLINE_MIN_STATIC_DEPTH` = 2 cellules statiques (un mur posé à plat fait donc de l'ombre) ou de `SKYLINE_MIN_DEPTH` = 3 cellules statiques ou poudre. L'ombre est groupée : sur une ligne, une suite de cellules non solides sous la ligne de ciel n'est peinte que si elle fait au moins `SHADE_MIN_RUN` = 6 cellules ou si ses deux bouts touchent du solide ou le bord du monde ; un rebord plus court ne trace pas de filet. Chaque rectangle sale est donc élargi de `SHADE_MIN_RUN - 1` colonnes de chaque côté avant d'être repeint. Eau : mêmes couleurs que la mer du décor (`water_colors(look)`), opacité 190 sur 255 (lave 220 ; mer opaque sur carte générée, voir ci-dessous), surface et fond peints à l'envoi.
- Mer des cartes générées : aucune mer peinte derrière la grille (`painted_sea` à faux, les cartes dessinées la gardent). Sous le niveau de la mer l'eau de la grille est opaque, avec une couleur calculée d'avance (`WaterColors::over_deep_sea`) ; un trou dans la mer montre le ciel.
- Décor (`scenery.rs`, `scenery_view.rs`) : modèle en f32 sans raylib, seedé à part, nourri par l'application (vent, avions, explosions, rectangle visible), non haché. Îles lointaines (parallaxe 0,2), nuages lointains (0,45), nuages proches qui dérivent avec le vent (0,8 cellule par seconde plus 5 fois le vent normalise), au plus 2 vols d'oiseaux (mouettes, oies, chauves-souris selon le look), bateaux et banquises sur la mer ouverte (`open_sea_runs`). Un nuage à 16 cellules ou moins d'un avion se disperse en 3 à 5 bouffées. Rien ne se répète par la carte graphique, la page contenant tout : une bande plus large que son image est dessinée en morceaux.
- Météo saisonnière (`weather.rs`) : neige (Hiver, Noël, Nouvel An), feuilles (Automne), feuilles sombres (Halloween), pétales (Printemps, Pâques), coeurs (Saint-Valentin), lucioles (Été, Fête nationale). Plafond `WEATHER_MAX` = 160 ; en partie densité 50 pour cent, vent du jeu ; à l'accueil la météo est dessinée après le décor lointain ; coupée en Économie et sans animations.
- Décor (`scene_view.rs`) : le décor en sprites (fleurs, buissons, galets, champignons, roseaux, cactus, herbe sèche, feuilles) est recalcule depuis la graine et n'est pas envoyé.
- Draw calls (`draw_stats.rs`) : `DrawStats` compte les appels par catégorie, remis à zéro à chaque image. Monde (texture), Décor (décor lointain, décor riche, fond d'accueil), Unités, Effets, Particules (dont la météo et les grains du fond), Interface, Texte. Il en déduit les lots envoyés à la carte graphique avec les règles de rlgl ; ce nombre est celui que compte WebGL sur les écrans vérifiés. Affichage dans F3 et dans le JSON du banc. Dans un enregistrement du profileur, chaque passe (décor, monde, interface) porte ses appels et ses lots.
- Contrôles du rendu : `bun run test:draws` dans `web/` compte les appels WebGL de chaque image de six scènes et échoue au-delà des plafonds (5 par image dans les menus ; 10 en moyenne et 15 au plus en partie). `bun run compare:images <site A> <site B>` joue huit scènes sur deux versions construites et compare les captures pixel par pixel. Les deux remplacent l'horloge de la page par une horloge virtuelle : une scène donne toujours les mêmes images.
- Options graphiques : particules (plafond par explosion), interpolation, secousses, lumière des explosions (trois cercles additifs, la seule option coûteuse), brouillard anime, animations, limite d'images, synchro verticale.
- Étiquettes de PV, nombres flottants et bulles : dessinés à l'échelle d'interface (au moins 1) avec contour d'un pixel de police ; couleur d'équipe mélangée à 35 pour cent de blanc.

## Thèmes du jour

Un thème (`Theme` dans `calendar.rs`) vaut une saison (Printemps, Été, Automne, Hiver) ou une fête (Noël, Nouvel An, Halloween, Pâques, Fête nationale, Saint-Valentin). En partie la saison vient de la partie, la fête toujours du calendrier ; sans saison de partie (accueil, leçons) tout vient de la date. Le paramètre `?theme=<nom>` (noms : `printemps`, `ete`, `automne`, `hiver`, `noel`, `nouvel-an`, `halloween`, `paques`, `fete-nationale`, `saint-valentin`) et l'argument de ligne de commande forcent un thème.

```mermaid
stateDiagram-v2
    [*] --> Calendrier
    Calendrier --> Theme : date du jour
    Calendrier --> Theme : forçage ?theme ou argument
    Theme --> Look : saison de la partie + fête
    Look --> PaletteTerrain : couleurs par matière
    Look --> Sprites : recoloration, calque, chapeau de neige
    Look --> Ciel : 4 bandes par look
    Look --> Meteo : neige, feuilles, pétales, coeurs
    Look --> Site : même calendrier en TypeScript
```

- Saisons de partie (`season.rs`) : réglage Désactivées, Au fil de la partie ou saison fixe, terrain Généré seulement. Au fil de la partie, la saison avance toutes les `SEASON_TURNS` = 3 tours, au début d'un tour, en boucle depuis le printemps. Effets (4 colonnes tirées par tick, `hash32(tick, colonne)`) : Hiver, l'eau de surface gèle et la neige tombe (1 chance sur 8) ; Printemps, la terre nue se couvre d'herbe (1 sur 8) ; Été, glace et neige de surface fondent (1 sur 4) ; Automne, le feuillage de surface disparaît (1 sur 16).
- Apparences (`crates/sf-assets/src/look.rs`) : les sprites ne sont pas dupliqués ; le sprite d'un look = sprite de base, recoloration par paires de clés, calque (`looks.sfs`), chapeau de neige (Hiver, Noël, Nouvel An). Les soldats ne portent aucun accessoire saisonnier. La neige hivernale de l'accueil (6 rangées de matière Neige) et le soleil d'été (`sky_sun`) sont du décor.
- Le site (`web/src/lib/season.ts` et le script inline de `app.html`) reprend exactement le calendrier de `calendar.rs` (test d'équivalence) ; `web/src/lib/credits.ts` liste les dépendances (page /crédits).

## Héros du site

La page d'accueil du site (`web/src/lib/sand/`) simule un tas de sable (`sand.dune`) posé sur le terrain, plus une pluie de grains ; le tas culmine à 35 % de la hauteur de la grille au centre (plafonné à 30 % de la largeur en écran étroit) et dépasse `grainLimit` : la pluie ne reprend que lorsqu'il redescend sous la limite. Le décor (fleurs, oeufs, citrouilles) est posé sur `duneTop`, les arbres sur `terrainTop` + 1 ; les canvas de décor et de sable sont opaques, le sable au-dessus. Le pointeur repousse les grains dans un rayon `REPEL_RADIUS` = 10 cellules : à chaque tick `repel`, puis `step`, puis `evict` (tant que le pointeur est présent) replacent les grains restés dans le cercle sur les colonnes les plus basses (14 colonnes de chaque côté), si bien que le creux reste ouvert et se comble après le départ du pointeur. Contraste testé dans `decor.test.ts` : luminance (0,299 / 0,587 / 0,114) des grains au moins 0,4 et du rocher au moins 0,2, écart moyen grains - rocher au moins 0,25 (rocher d'hiver et de Noël assombri, `#3c5268`).

## Mode dev et intégration statique des données

Le menu Développement (build debug natif uniquement) ouvre cinq outils : éditeur de sprites et d'animations, éditeur de sons, éditeur de chat et réactions, terrain d'essai, salon simulé. Aucun n'est dans la version publiée : chaque branche est gardée par `DEV_TOOLS`, constante fausse en release, et `cargo xtask web --release`, `site --release`, `package` et les versions mobiles publiées échouent si le fichier produit contient encore un outil de développement (`xtask/src/shipped.rs`).

```mermaid
stateDiagram-v2
    [*] --> Dev
    Dev --> Sprites : Sprites
    Dev --> Sons : Sons
    Dev --> Chat : Chat et réactions
    Dev --> Essai : Terrain d'essai
    Dev --> Salon : Salon simulé
    Sprites --> Fichier : Ctrl+S
    Sons --> Fichier : enregistrer
    Chat --> Fichier : enregistrer
    Fichier --> Sources : source_dir existe
    Fichier --> Memoire : sinon, message
    Sources --> Rechargement : table rechargée
    Essai --> Partie : commandes de debug, humeurs, thème, vitesse
    Salon --> Partie : trois joueurs simulés, latence, gigue, pertes, coupures
```

- Les éditeurs écrivent dans `crates/sf-assets/data/` via `source_dir()` (le dossier `crates/sf-assets` trouvé à l'exécution en remontant depuis `CARGO_MANIFEST_DIR` ou le dossier courant) seulement si ce dossier existe ; sinon rien n'est écrit et un message l'indique. Cmd vaut Ctrl pour les raccourcis sur macOS.
- Chat et réactions : le fichier `chat.sft` (messages rapides et répliques par situation) alimente `chat_table.rs` ; les réactions des personnages (`reactions.rs`) sont purement visuelles, hors de `Game`, une par unité choisie par priorité (Blessé, Noyade, Chaud, Peur, Froid, Moquerie, Rire, Joie, Tristesse, Soulagement, Étourdissement, Sueur) ; bulle avec réplique facultative, trois au plus à l'écran, une toutes les 4 s par unité. Messages rapides : touche T (R3 à la manette, bouton de discussion en tactile), huit messages, délai de 2 s entre deux messages d'un joueur, bulle de 3 s.
- Terrain d'essai : applique des commandes de debug (`Game::apply_dev`), déclenché une humeur, change le thème, règle la vitesse de simulation.
- Salon simulé : une partie en ligne contre trois joueurs simulés, avec un panneau pour abîmer la connexion de chacun (voir "Réseau d'essai").
- Intégration statique : tout fichier de `data/` est inclus au binaire par `include_str!` ou `include_bytes!` ; hors `dev/`, les réglages, le lien profond et le banc, `sf-app` ne lit aucune donnée à l'exécution. Un test garantit que chaque fichier de `data/` est référence. Voir `docs/ASSETS.md`.

## Tests et vérification continue

`cargo xtask test` et `cargo xtask ci` ne refont que ce qu'une modification peut toucher, et le résident fait ce travail dès l'enregistrement.

### Un verdict par test (`tools/xtask/src/suite/`)

- Chaque crate a un seul binaire de tests d'intégration, `tests/suite/main.rs`, avec un module par sujet : une édition de liens au lieu d'une par fichier.
- La clé d'un test est l'empreinte de tout ce qu'il peut atteindre : les fonctions et les données accessibles depuis lui, lues dans les fichiers objets que rustc garde pour la compilation incrémentale (`objects.rs`) et reliées en graphe (`graph.rs`), l'environnement de compilation, les fichiers de sa crate s'il peut lire le disque (`scope.rs`), les variables `PROPTEST_`. Les numéros de ligne et les chemins absolus sont masqués : un commentaire ajouté ne relance rien.
- Un succès est rangé sous sa clé dans `target/xtask/proven.bin` du dépôt principal, commun à tous les espaces de travail. Un échec n'est jamais gardé, ni un test dont le processus s'est mal terminé ou dont les fichiers ont changé pendant qu'il tournait.
- Quand la lecture est incomplète, la clé couvre le binaire entier : objet illisible, format autre qu'ELF (macOS, Windows), crate sans cache incrémental (`sf-core`).
- Le formatage, clippy et le site suivent la même règle, avec des clés sur le contenu des fichiers (`checks.rs`).
- La sélection se prouve par mutation : des fautes injectées un peu partout, et chaque test que la suite complète voit échouer doit aussi être relancé par la sélection.

### Résident (`resident.rs`, `pipeline.rs`, `state.rs`)

Un processus par espace de travail, lancé par la première commande `test` ou `ci` qui a dû travailler. Il surveille les dates et les tailles des fichiers (`tree.rs`), vérifie tout ce que `cargo xtask ci` vérifie, et écrit chaque étape dans `target/xtask/state.json` avec l'empreinte de l'arbre.

```mermaid
stateDiagram-v2
    [*] --> Repos : première commande test ou ci
    Repos --> Attente : fichier modifié
    Attente --> Travail : 300 ms de calme, ou commande en attente
    Travail --> Attente : fichier modifié, processus tués
    Travail --> Repos : verdict écrit
    Repos --> [*] : 30 min sans activité, xtask modifié ou resident stop
```

- Étapes : compilation, tests rapides, tests lents ; formatage et site en parallèle, clippy après les tests rapides. Chaque binaire de tests est lancé dès qu'il est compilé, pendant que rustc finit les autres. Une commande n'attend que les étapes dont elle a besoin.
- Une commande relit l'arbre, puis affiche le verdict s'il porte la même empreinte. Sinon elle demande le travail au résident (fichier `ask`) et l'attend ; sans résident, elle travaille elle-même.
- Un verdict n'est écrit que si l'arbre n'a pas bougé pendant le travail. Un verdict rouge n'est lu qu'une fois : la commande suivante relance les tests en échec.
- `xtask` se compile dans son propre profil (`outillage`), donc dans un autre dossier que le jeu : une commande n'attend jamais la compilation du résident pour démarrer.
- Pas de résident en CI. Sur GitHub, une pull request fait confiance aux verdicts enregistrés par main ; main relance tout.

## Profilage

`sf-profile` enregistre où passe le temps. Il existe dans les builds de débogage et avec la feature `profile` ; dans la version publiée, les mêmes appels sont des fonctions vides (`sf_profile::ENABLED` vaut `false`).

```mermaid
flowchart LR
    probes["Points de mesure : sf-sim, sf-game, sf-session, sf-app"] --> ring["Tampon circulaire en mémoire"]
    ring -->|"120 dernières images"| overlay["panneau F3"]
    ring -->|"F9 : ce que contient le tampon"| file["fichier .sfprof"]
    record["cargo xtask profile record"] -->|"lance une partie de bots"| file
    file --> report["cargo xtask profile report, frame, diff"]
    file --> view["cargo xtask profile view : page HTML"]
    file --> trace["cargo xtask profile export : Perfetto"]
```

| Mesure | Contenu | Appel |
|---|---|---|
| portée (`Span`) | un travail avec un début et une fin, imbriqué dans un autre | `let _tick = sf_profile::span(Name::Tick);` |
| intervalle (`Interval`) | une attente qui en chevauche d'autres (blocage réseau, délai d'une commande) | `interval(piste, nom, début, fin)` |
| compteur (`Counter`) | une quantité : cellules lues, appels de dessin, paquets | `counter(nom, valeur)` |
| marque (`Mark`) | un instant numéroté | `mark(nom, valeur)` |

- **Catalogue** (`catalogue.rs`) : la liste fermée des noms, avec leur clé (`simulation.monde`), leur piste (Image, Simulation, Rendu, Réseau, puis une par pair) et leur unité. Une nouvelle mesure s'ajoute là, puis s'appelle à l'endroit mesuré.
- **Fichier `.sfprof`** : quelques lignes de texte (contexte, pistes, noms) puis un événement de 16 octets par mesure. Il se décrit lui-même : un enregistrement reste lisible quand le catalogue change.
- **Réseau** : la piste Réseau porte le travail et les blocages de la machine ; chaque pair a la sienne, où l'hôte écrit une fois par seconde les paquets et les octets envoyés et le retard en ticks. Dans les enregistrements de `net-stress`, chaque commande y laisse deux intervalles de même départ : `reseau.trajet` jusqu'à son arrivée dans le journal du pair, `reseau.commande` jusqu'à son effet chez lui.
- **Travail et attente** : `image.attente` (synchro verticale) et `reseau.simules` (pairs simulés d'un salon d'essai) ne comptent pas dans le temps de travail d'une image. Le budget est de 16,7 ms.
- **Boîte noire** : le jeu de développement enregistre tout le temps, dans un tampon d'un million d'événements (16 Mo). Quand une partie saccade, F9 écrit ce qui vient de se passer dans `target/profils/jeu-<heure unix>.sfprof` (téléchargement sur le web). Le panneau F3 montre le temps de travail des 120 dernières images et, pour la dernière image en retard, le poste qui a pris le plus de temps.
- **Lecture** : `report` pour un agent ou un terminal (100 lignes au plus : les postes, leur coût par cellule ou par colonne, les images et les ticks les plus chers), `view` pour explorer à la souris, `diff` pour prouver un gain (il échoue si un poste ralentit de plus de 10 %).

### Enregistrer une partie

`cargo xtask profile record [--scenario <nom>] [--size <taille>] [--seconds <n>] [--seed <n>] [--web] [--net <réseau>] [--role <hote|invite>] [--out <fichier>]` construit le jeu optimisé avec les points de mesure, lui fait jouer une partie de bots sans personne au clavier, puis affiche le rapport. Sans option : le scénario `partie`, la carte Immense, 20 s, graine 1. Le fichier va dans `target/profils/`, avec la révision git dans son nom. `--web` joue la partie dans Chromium, sur une page isolée où l'horloge est précise à 5 us près au lieu de 100. Sans écran, la version native passe par `xvfb-run`.

- La même graine rejoue la même partie : deux enregistrements se comparent tick par tick avec `profile diff`.
- Les scénarios sont ceux de l'exemple `stress` (`sf_game::stress`) : `explosions`, `deluge`, `reactions`, `avions`, `partie`, `tout`.
- `--net local`, `bon`, `moyen` ou `mauvais` joue la `partie` dans le salon simulé, en invité, ou en hôte avec `--role hote`. Le travail des trois autres joueurs (`reseau.simules`) est compté hors de l'image. Les entrées arrivent alors selon l'horloge : deux enregistrements en ligne ne sont pas identiques tick par tick.
- Le jeu lui-même reçoit `--profile <secondes>` en natif et `?profile=<secondes>` sur le web, et finit par une ligne `profil : <chemin>` ou `profil : erreur : <raison>`. La version publiée ignore ces options.

### Page de lecture (`tools/xtask/assets/profile-viewer.html`)

`cargo xtask profile view <fichier> [<second fichier>]` écrit une page HTML autonome dans `target/profils/` et l'ouvre dans le navigateur (`--no-open` pour l'écrire seulement). Un enregistrement d'une minute donne une page de 17 Mo, prête en moins d'une seconde.

- **Frise** : une barre par image sur tout l'enregistrement, rouge avec un triangle au-delà du budget. Un clic cale la vue sur l'image ; `n` et `p` vont d'une image hors budget à l'autre.
- **Pistes** : les portées imbriquées par piste, les intervalles sur des lignes séparées quand ils se chevauchent, puis les compteurs en courbes. Molette ou pincement pour zoomer, glisser pour se déplacer, double-clic pour caler une portée.
- **Panneau** : la portée choisie, son temps propre, sa part de l'image, ses compteurs, ses enfants et la répartition de toutes les portées du même nom.
- **Tableau** (`t`) : les postes de la partie visible, avec les règles de `profile report` ; `c` copie le rapport en texte.
- **Deux fichiers** : les pistes l'une sous l'autre, alignées sur le même tick, et l'écart en pourcentage dans le panneau.

Les données sont des colonnes en base64 dans la page. `bun run test:viewer <page>` dans `web/` contrôle une page dans Chromium : temps d'ouverture, zoom, sélection, tableau, copie.

## Accueil vivant

Le fond du menu principal est une carte générée Petite (île de 416x216, grille de 736x216 avec la mer, 2 joueurs, graine du lancement) peuplée d'habitants (8, 6 en Économie) qui ne meurent jamais ; sprites du jeu aux couleurs de `Team::ALL`. Cycle (`home/cycle.rs`) : Calme 10 s, Alerte 2 s, Raid 16 s, Accalmie 3 s, Reconstruction 16 s au plus, Fête 3 s.

```mermaid
stateDiagram-v2
    [*] --> Calme
    Calme --> Alerte : 10 s, caisse parachutée ramassée
    Alerte --> Raid : 2 s
    Raid --> Accalmie : 16 s, 2 ou 3 avions, 5 à 7 missiles chacun
    Accalmie --> Reconstruction : 3 s
    Reconstruction --> Fete : carte égale à la copie d'origine, 16 s au plus
    Fete --> Calme : 3 s
```

Sur l'accueil, une couche d'herbe de 3 rangées couvre le sol au printemps, en été, à Pâques, à la fête nationale et à la Saint-Valentin (palette d'été vert vif, de printemps tendre) ; en partie l'herbe suit la saison de la partie. Le sol et les îles lointaines suivent le même look.

Pendant le Raid les habitants courent à 20 à 40 colonnes du dernier impact ; ensuite ils reconstruisent la carte avec un mur de roche jusqu'à retrouver la copie d'origine (la carte est reconstruite quand deux relevés propres se suivent, matière mobile toléré jusqu'à 150 cellules). Ils restent à 8 colonnes au moins des bords de l'île (`LAND_MARGIN`). Le décor saisonnier de l'accueil (sapins, arbres, citrouilles, fleurs selon le look : 8, 6, 7 et 12 par plan, `home/scene.rs`) est posé sur le sol sec à chaque image et masque si le sol est creuse ; le soleil d'été est dessiné derrière le terrain.

## Applications mobiles

Les deux applications exécutent le même `sf_app::run` que le bureau. Ce qui dépend du système est dans `crates/sf-app/src/platform/` (`android.rs`, `ios.rs`, et leurs règles pures testées sur l'hôte dans `android_rules.rs` et `ios_rules.rs`). Le réseau est le WebRTC natif de `sf-net`, ou le Bluetooth sans internet (voir Jeu à proximité).

```mermaid
flowchart LR
    subgraph Android
        A[GameActivity, NativeActivity en Kotlin] --> L[libsandfight.so, crate sf-mobile]
        L --> RA[raylib Android, EGL et OpenGL ES 3]
        A <-->|JNI| P1[platform/android.rs]
    end
    subgraph iOS
        M[sandfight, SDL_RunApp] --> RI[raylib sur SDL3, OpenGL ES 3]
        RI --> S[SDL3.framework]
        S <--> P2[platform/ios.rs]
    end
    L --> APP[sf-app]
    M --> APP
```

### Android

- Construction : `xtask` compile `sf-mobile` pour arm64-v8a, armeabi-v7a et x86_64 avec le NDK, copie les bibliothèques dans `jniLibs`, puis Gradle assemble l'APK (`minSdk` 26). La version vient du workspace cargo.
- `GameActivity` garde l'écran allumé, impose le paysage, pose de vrais champs de saisie (`EditText`, clavier avec "Terminé" et collage du système) par-dessus les champs dessinés, et fournit presse-papiers, matériel et liens `sf://`.
- Le bouton Retour est traduit pour le jeu ; au menu principal il ferme l'application.

### iOS

- Construction, sans projet Xcode : `xtask` télécharge SDL3 (version et SHA-256 fixés), compile les sources C de `raylib-sys` avec `xcrun clang` pour SDL et OpenGL ES 3, lance `cargo build` avec `raylib-sys` en `nobuild`, puis assemble `Sand Fight.app` (binaire, `Info.plist`, icône, `SDL3.framework`) et l'ipa.
- `mobile/ios/include` fournit les en-têtes `GLES3` attendus par raylib et les noms OpenGL absents du SDK Apple.
- L'écran n'est pas le tampon 0 : les liaisons de tampon de raylib sont redirigées vers la vue SDL.
- Les champs de texte sont ceux du jeu ; SDL ouvre le clavier et `ios.rs` rejoue les frappes une par image. Le bouton "Coller" de l'écran Rejoindre remplace le collage du système. "Quitter" n'est pas proposé.

### Vie de l'application et partie en ligne

En arrière-plan, la boucle de jeu s'arrête et le son est coupé, donc la session réseau n'est plus traitée. Les moments exacts diffèrent :

- Android : la boucle s'arrête dès la perte du focus (`APP_CMD_LOST_FOCUS`, par exemple le volet des notifications ou une boîte du système), le son n'est coupé qu'à la mise en pause de l'activité (`APP_CMD_PAUSE`) et revient à `APP_CMD_RESUME`. Une simple perte de focus laisse donc finir les sons déjà lancés (lu dans le code, non essayé).
- iOS : la boucle et le son sont arrêtés au passage en arrière-plan et reprennent au retour au premier plan. Une interruption qui rend seulement l'application inactive (centre de contrôle, notifications) n'est pas traitée : le jeu et le son continuent.

- Hôte en arrière-plan : la partie est suspendue pour tous. Un invité qui ne reçoit rien pendant 15 s (`HOST_SILENCE_MS`) en construction ou en jeu quitte la partie ; un retour de l'hôte avant ce délai la reprend.
- Invité en arrière-plan : la partie continue chez les autres. Au retour il rattrape si la connexion a tenu ; si elle est perdue, l'hôte le retire.
- iOS suspend le processus peu après le passage en arrière-plan : la connexion peut alors tomber. Ces cas n'ont pas été essayés sur des appareils.

### Liens d'invitation

Un lien `sf://join/CODE` reçu par l'application mobile, au démarrage ou pendant qu'elle tourne, suit `links.rs` :

- joueur dans un salon ou une partie, lien du même code et du même serveur : rien ;
- joueur dans un salon, une partie, une construction, une mission ou une leçon, autre lien : une question propose "Rejoindre" ou "Rester" (Échap et Retour valent "Rester"). Rien n'est quitté avant la réponse, la session en ligne reste traitée et un nouveau lien remplace le précédent. Un salon invité ne passe à la partie lancée par l'hôte qu'après la réponse ;
- serveur de signalisation différent du serveur par défaut : l'écran Rejoindre est prérempli sans connexion, qui demande un appui sur "Rejoindre" ;
- sinon : le salon est rejoint directement.

Sur ordinateur et sur le web, le lien de démarrage rejoint directement.

### Clavier

Quand le système referme le clavier d'iOS, `ios.rs` arrête la saisie (`SDL_EVENT_SCREEN_KEYBOARD_HIDDEN`) pour que le champ puisse être rouvert. Le passage d'un champ à un autre garde le clavier.

### Contrôles

- `.github/workflows/mobile.yml` : un travail par système, appelé par `ci.yml` sur main, ou lancé par l'étiquette `android` ou `ios` d'une pull request, ou à la main. Android : construction, tests Gradle, puis `mobile/android/smoke.sh` sur émulateur. iOS (macos-26) : application du simulateur, `mobile/ios/smoke.sh` (démarrage, paysage, arrière-plan et retour, lien d'invitation, ouverture à froid par le lien, journal sans panique), puis ipa.
- `crates/sf-app/src/suite/android_smoke.rs` recalcule les positions touchées par `mobile/android/smoke.sh` pour toute marge basse de 0 à 48. Le scénario Android vérifie aussi que le texte saisi apparaît dans le champ ; le scénario iOS ne peut pas taper dans le simulateur et ne le vérifie pas.
- `.github/workflows/release.yml` : les tests Linux, Windows et macOS de `desktop.yml` passent d'abord et arrêtent tout s'ils échouent. APK et ipa sont dans des travaux séparés, dont l'échec n'empêche ni les archives de bureau ni les pages. Les étapes d'outillage sont partagées dans `.github/actions/`.

### Limites connues

- Partie en ligne : voir ci-dessus, l'hôte doit rester au premier plan.
- Android : au passage en arrière-plan, raylib détache le contexte OpenGL ES sans le détruire. Si le système le détruit quand même, les textures et les shaders ne sont pas recréés : l'affichage reste faux jusqu'au redémarrage de l'application.
- iOS : la touche de validation du clavier affiche "retour" et non "Terminé" ; pas d'appui long pour coller.
- iOS : miniaudio ouvre la session audio en `PlayAndRecord` : le son devrait ignorer l'interrupteur silencieux et interrompre la musique d'autres applications (lu dans le code, non essayé).
- Le lien copié depuis une application est le lien web ; l'ouvrir lance le navigateur. Seul `sf://join/CODE` ouvre l'application.
- iOS : paquet non signé, pas de publication dans un magasin ; le rendu se fait à la résolution en points.
- Les scénarios automatiques couvrent l'émulateur et le simulateur, pas d'appareil réel : plusieurs doigts, manette et son restent à vérifier.

