# Choix techniques

## Simulation

- Les chunks de 64x64 gardent un rectangle sale et se rendorment quand rien ne bouge ; seul le mouvement coûte du temps.
- Les rangées de liquide partiellement remplies continuent de couler (scintillement de surface) : la scène de calme remplit ses bassins exactement et la phase Settle de la partie s'appuie sur son plafond de ticks. Une règle d'amortissement reste possible.
- Le feu au contact de l'eau s'éteint toujours et l'eau devient de la vapeur avec une chance sur 4 ; is_settled exige aussi une file d'explosions vide.
- La borne fall_damage_thresholds est 30..=33 (mesure 32) car la discrétisation en ticks change vel.y à l'impact.

## Jeu

- STATS_SIZE vaut 150x76 ; GridView::invalidate est appelé après chargement et effacement.
- Un tick qui porte SelectWeapon ne tire jamais une arme à l'appui.
- Le repli des bots s'éloigne de l'ennemi le plus proche ; trois niveaux : Facile, Moyen, Difficile.
- Un forfait avant l'apparition des unités attend la phase Drop.
- Le menu d'armes bascule au relâchement du clic droit sans glisser (moins de 4 px).
- Le test de partie à deux bots ne tourne qu'en release (trop lent en debug).

## Réseau

- Le client suit le comportement mesuré du cloud PeerJS (docs/research/webrtc.md) : le cloud ferme les émetteurs de charges non PeerJS, ne garde aucune file, ignore la clé et ne relaie jamais un LEAVE client.
- SignalPayload reprend la forme PeerJS OFFER/ANSWER avec nos données dans metadata ; pas de Reject, pas d'envoi de Candidate.
- sf-signal copie le cloud : pas de file, EXPIRE immédiat, refus de handshake en 403 et 400, 1009 au-dessus de 20000 octets, schéma strict optionnel.
- La version des métadonnées est vérifiée par sf-session et non par le coeur de connexion ; le coeur est sans I/O.
- Le backend natif utilise webrtc 0.21.3 avec un bind UDP sur 0.0.0.0:0 ; le backend navigateur est crates/sf-app/js/sf_net.js.
- Le lockstep est cadencé par l'hôte ; corrupt_for_test désynchronise par un pas local de plus.
- Les mentions de version et de checksum servent à détecter les désynchronisations, avec resynchronisation depuis l'hôte.

## Application

- L'application raylib sert le natif et le web depuis le même code ; police pixel, icônes Lucide, sons.
- GuiToggle de raygui ne renvoie jamais sa valeur : le helper toggled() la reconstruit.
- La pause lit Escape par un EscapeLatch une fois par frame (is_key_down) et appelle blank_frame avant chaque retour anticipé, car raylib ne met à jour le clavier que dans EndDrawing.
- Le canvas web suit sa taille CSS à chaque frame (resize_target).
- Le panneau d'interface fait 176 px et les libellés tiennent dans leurs boutons.
- Les armes comptent 14 types, avec mines, caisses et mort subite ; SAVE_VERSION vaut 2.
- Le rasterizer d'icônes garde un décalage d'un demi-pixel et un seuil d'encre alpha >= 96 plutôt que 128 : avec la règle littérale, les traits d'1 px aux échelles 2 et 3 tombent entre deux pixels et les contours cassent.

- Toute animation visuelle avance avec le temps réel (get_frame_time plafonné à 0,1 s), jamais avec le nombre d'images ; la simulation garde son pas fixe de 1/60 s (Timestep) et le rendu ne lit que son état.
- anim.rs : lissage exponentiel damp(courant, cible, taux, dt) = courant + (cible - courant) * (1 - exp(-taux * dt)), identique à 30, 60 ou 144 images/s ; easings cubic et back et Tween pour les durées fixes.
- Caméra : le niveau de zoom visé reste entier (1 à 6) et le zoom affiché est un f32 qui le rejoint en environ 0,2 s ; il se cale exactement sur l'entier au repos, donc le rendu reste pixel parfait. La cellule sous le curseur est mémorisée au cran de molette et replacée à chaque pas.
- GridView garde sa cible de rendu pendant une animation de zoom (taille calquée sur le zoom le plus petit entre l'affiché et le visé) et ne la redimensionne qu'une fois au repos : pas de réallocation à chaque image.
- Suivi : le foyer est un f32 lissé (taux 9 pour un projectile, 5 pour une unité) ; après un déplacement manuel il repart de la position courante de la caméra ; l'entrée en combat et le changement de zone en construction glissent au lieu de sauter.
- Les effets (anneaux d'explosion, secousse, brouillard, marqueur d'unité active) sont en secondes : 0,2 s pour l'anneau, 1/6 s pour la secousse, 15 cellules/s pour le brouillard ; la secousse décroît en carré et oscille à 30 et 15 Hz.
- Chaque changement d'écran lance un voile de la couleur du fond qui s'efface en 0,25 s, dessiné en dernier ; les écrans de menu y ajoutent une entrée de contenu (fondu et montée de 10 px, cascade de 35 ms au menu principal) via GuiSetAlpha et un décalage vertical : les boutons sont dessinés et testés à la même position, un clic ne peut pas viser un autre bouton.
- L'état d'animation du HUD (barres d'équipe avec traînée de dégâts, jauge de vent, menu des armes, pulsation du minuteur) vit dans HudAnim côté rendu, jamais dans Game ; les zones cliquables du menu des armes restent celles de hud_layout.
- Les touches de combat sont des actions (bindings.rs) à deux emplacements ; le code touche suit la position physique QWERTY de raylib, donc à la capture on mémorise aussi le caractère tapé (get_char_pressed) pour afficher le bon libellé sur un clavier AZERTY. Échap n'est jamais personnalisable.
- Les réglages sont un JSON versionné avec #[serde(default)] partout : fichier partiel ou ancien accepté, champ inconnu ignoré, touche inconnue ignorée, fichier invalide remplacé par les défauts avec un avertissement. Natif : fichier écrit atomiquement (temporaire puis rename) dans le dossier de configuration de l'OS ; web : localStorage clé sandfight.settings via sf_storage_get et sf_storage_set (sf_net.js).
- L'écran Réglages défile par lignes entières (molette et barre) plutôt qu'au pixel : pas de scissor, et les lignes visibles sont toujours complètes. Pendant la capture d'une touche, le texte "Appuyez sur une touche" est affiché sous la liste car il ne tient pas dans un bouton.
- Depuis la pause, l'écran Réglages pompe le réseau comme la pause (pump_paused) pour garder la connexion en ligne.
- Les réglages graphiques (GraphicsSettings, section graphics du JSON, enums sérialisées par nom) ne touchent jamais Game, World, TickInput ni le pas de simulation de 60 ticks/s : deux joueurs en ligne avec des réglages différents restent synchronisés. Un préréglage écrit toutes les valeurs sauf la synchro verticale et l'affichage des performances ; modifier une option à la main passe en Personnalisé. Une valeur de graphics illisible est remplacée par les défauts sans perdre les touches (désérialisation indulgente de ce champ).
- Cadence : natif via set_target_fps (0 pour illimité). La synchro verticale s'applique à chaud : raylib 6 appelle glfwSwapInterval dans SetWindowState et ClearWindowState avec FLAG_VSYNC_HINT, donc aucun redémarrage n'est nécessaire et la valeur est seulement lue avant raylib::init pour créer la fenêtre dans le bon état. Web : la boucle suit requestAnimationFrame ; "30" utilise emscripten_set_main_loop_timing(EM_TIMING_RAF, 2), appelé après emscripten_set_main_loop_arg (sans boucle, la fonction échoue) ; la synchro verticale et les limites natives sont masquées.
- L'option Animations désactivée ne duplique aucune logique : le pas de temps donné à la caméra, au suivi et à l'état du HUD devient INSTANT_SECONDS (motion_dt), ce qui amène chaque amortissement et chaque Tween à sa valeur finale en un appel ; le voile et l'entrée des écrans lisent un âge d'écran infini. Les effets de jeu (anneaux, secousse, particules) ne dépendent pas de cette option.
- Interpolation : Timestep::alpha (reste de l'accumulateur divisé par TICK_SECONDS) et Motion (interp.rs), copie des positions des unités et des projectiles prise juste avant chaque tick côté rendu. Le décalage affiché est (précédent - courant) x (1 - alpha), converti en pixels ; au-delà de 24 cellules d'écart (téléportation, réapparition) il est nul. Les projectiles sont retrouvés par arme, propriétaire et âge - 1. La caméra suivie reçoit le même décalage comme avance sur sa cible. Un client distant avance d'un tick par image : l'interpolation y est coupée.
- Particules : débris purement visuels dans particles.rs, générés à GameEvent::Explosion avec les couleurs du terrain restant autour de l'impact (World::write_rgba, lecture seule), gravité et durée de vie en secondes réelles, RNG xorshift locale distincte de celle de la simulation, plafond global par niveau. Éclairage : Effects::lights, trois cercles additifs de rayons 1,8, 1,2 et 0,7 fois celui de l'explosion qui s'éteignent en 0,2 s.
- Mise à jour du terrain à 30 Hz : GridView garde un DirtyBuffer qui accumule les rectangles sales et ne les rend à plan_upload qu'après 1/30 s de temps réel (tolérance 2 ms), donc une image sur deux à 60 images/s et aucune perte ; une invalidation totale vide le tampon.
- Le brouillard non animé est dessiné avec un temps nul (même passe de tuiles) : une texture pré-rendue n'apporterait rien tant que le brouillard n'est dessiné que pendant la construction.
- Banc de mesure : sandfight --bench-graphics [secondes] (natif seulement, module bench_run) joue pour chaque préréglage et chaque mode (libre, limite, vsync) puis pour des variantes d'options une partie de 4 bots sur Immense avec la même graine, via App::start_bench_match qui passe par le chemin normal de new_run ; les mesures passent par une sonde optionnelle (BenchProbe) appelée depuis battle_frame, donc le jeu normal n'est pas modifié. Les sauts de caméra comparent le pas en pixels à 3 fois la vitesse médiane (pas à 3 fois le pas médian, qui dépend de la cadence) avec un plancher de 4 px. Les durées d'animation sont mesurées au passage de 90 % de la progression avec interpolation dans l'image, car l'arrêt par seuil des amortissements varie d'une image.
- Mesure : seule la lumière des explosions coûte (environ +0,6 ms par image sur M4, soit presque le double) ; interpolation, particules (jusqu'à 400 grains) et terrain à 30 Hz sont gratuits sur cette machine. La lumière est donc réservée à Ultra.
- Zoom en combat : la molette zoome sous le curseur et suspend le suivi (pan_idle remis à zéro, reprise amortie comme après un déplacement manuel) ; les touches zooment autour du centre de l'écran et laissent le suivi actif (battle_zoom).
- Libellés de touches : en natif, raylib 6 expose GetKeyName (glfwGetKeyName avec le code de touche physique), lu à l'ouverture des Réglages (key_names) et utilisé seulement pour les liaisons sans caractère saisi ; ainsi W s'affiche Z sur AZERTY. Sur le web raylib 6 ne l'implémente pas (rcore_web.c) : les libellés restent ceux de la disposition QWERTY tant qu'aucun caractère n'a été saisi à la capture ; un accès à KeyboardEvent.key demanderait du JS dédié et n'a pas été fait.
- F3 est partagé entre le bac à sable et le combat : la valeur est sauvegardée dans graphics.show_stats, et en combat l'incrustation affiche images par seconde, durée d'image, coût moyen d'un tick et nombre de particules.
- Manettes : pas de version native PS4/PS5 (kit Sony sous contrat) ; toute manette vue par raylib/GLFW (DualShock 4, DualSense, génériques) joue le jeu complet, première manette disponible seulement. gamepad.rs sépare la conversion pure (PadState vers actions, zone morte 0,25, stick gauche comme croix) de la lecture raylib.
- Les actions de manette passent par FrameInput.actions_down et actions_pressed : BattleControls les traite comme des touches liées, sans toucher à la simulation. Liaisons manette dans Settings.gamepad (section tolérante), onglet Manette ; Options annule la capture, Share cycle les mèches 1 à 5 tant qu'aucune action n'utilise Share.
- Menu des armes à la manette : la croix déplace un curseur entre les cases (move_focus sur hud.weapon_cells), Croix valide en SelectWeapon, Rond ou Triangle ferme ; la touche de tir reste muette jusqu'au relâchement pour ne pas tirer en validant.
- Navigation des menus : nav.rs enregistre les zones cliquables de la frame dans ui.rs (boutons et bascules via UiResources::button et toggled), le focus est déplacé à la croix et au stick avec répétition (0,4 s puis 0,12 s), Croix valide, Rond revient comme Échap, Options met en pause. Le focus n'apparaît qu'après une pression de manette et disparaît au mouvement de souris.
- Construction : le stick gauche déplace le curseur système (500 px/s) et Croix peint tant que le focus de menu est masqué ; la croix directionnelle montre le focus pour les boutons du panneau. L1 et R1 font défiler les listes de Réglages.
- Web : raylib-emscripten lit navigator.getGamepads par emscripten_get_gamepad_status ; le navigateur n'expose la manette qu'après une première pression de bouton, donc l'écran peut ignorer la manette jusque-là. Aucune aide du HUD ne cite de touche, donc rien à remplacer par des noms de boutons.
- Clavier, manette et toucher alimentent ensemble FrameInput.actions_down et actions_pressed (concaténation sans doublon) ; la pause vient d'Échap, d'Options manette ou d'Options tactile, et le focus de navigation manette est masqué dès qu'un toucher est posé.
- Manette tactile (touch.rs, touch_view.rs) : la partie pure reçoit des points (id, position) et rend actions_down, actions_pressed et une demande de pause dans FrameInput, que BattleControls traite comme des touches liées ; aucune action n'a été ajoutée à bindings. Un doigt qui commence sur la manette lui reste attaché jusqu'au relâchement (il glisse d'une branche de la croix ou d'un bouton à l'autre) et ne clique jamais le terrain ; un doigt qui commence ailleurs est un doigt de terrain.
- Les touchers sont lus en wasm seulement (get_touch_point_count) : natif, raylib remplit déjà la souris et un toucher ne doit pas être compté deux fois. En wasm, raylib convertit le premier doigt en souris et le deuxième en clic droit ; tant qu'un doigt est posé, les champs souris de FrameInput sont donc remplacés par ceux du toucher (un doigt de terrain = clic gauche, deux doigts = right_down plus mouse_delta du centre pour déplacer la caméra, écart des doigts = molette). Le bac à sable et la construction reprennent ce chemin sans autre code, et raygui valide un toucher d'au moins une image à la relâche.
- Commandes tactiles : Auto affiche la manette au premier toucher et la masque à la première touche ou au premier mouvement de souris, ignorés pendant 1 s après un toucher ; Toujours et Jamais forcent. La manette est dessinée au-dessus du combat seulement, avec des primitives raylib (pas de glyphe Unicode), à partir de la plus petite dimension de l'écran, sous la barre du haut et au-dessus de la carte de l'arme choisie ; une partie qui touche le menu des armes ouvert est désactivée.
- Le bouton de mèche cycle de la mèche courante du jeu (fuse_seconds) vers la suivante, 1 à 5, et affiche cette valeur.

## Web et site

- site/ : SvelteKit 3 (bun), Svelte 5, Tailwind 4, daisyUI 5 avec le thème sandfight, Pixelify Sans, @lucide/svelte, adapter-static.
- L'accueil lance le jeu en plein écran sur /play, qui embarque le wasm depuis /game/ ; /sh et /ps.txt servent les scripts d'installation.
- Les liens d'invitation web sont https://<site>/play#join=... (page_base = origin + pathname) ; l'accueil redirige un #join= vers /play.
- SvelteKit 3 n'a plus $env/static/public ni $lib : PUBLIC_SITE_URL et PUBLIC_GITHUB_REPO sont déclarées dans site/src/env.ts et l'alias est #lib/.
- Dépôt par défaut julesgrc0/sandfight et site https://sandfight.app tant qu'aucun remote n'existe ; modifiables par variables d'environnement au build.
- Déploiement sur GitHub Pages par pages.yml (push sur main, workflow_dispatch, workflow_call) ; release.yml l'appelle après l'envoi des archives, car une release créée avec GITHUB_TOKEN ne déclenche aucun autre workflow. Réglage requis : Settings > Pages > Source = GitHub Actions.
- paths.base est lu depuis BASE_PATH (fourni par actions/configure-pages) ; static/.nojekyll fait servir _app.
- Le script Windows est servi en /ps.txt : Pages déduit le type MIME de l'extension et un fichier sans extension part en octet-stream.
- La dernière release est lue au build dans +page.server.ts (GITHUB_TOKEN côté build uniquement) ; sans release, les liens pointent vers releases/latest/download.
- /play est généré en play.html, que GitHub Pages sert pour /play.
- Les scripts d'installation ne remplacent que les fichiers de l'archive.
- Mobile : /play interdit le zoom (meta viewport modifiée à la volée sur /play puis restaurée), mettent touch-action: none et bloquent la sélection et le menu contextuel de l'appui long, demandent le plein écran au premier touchend (seul événement qui donne l'activation utilisateur) quand l'API existe, et affichent "Tournez votre appareil pour jouer" en portrait sur un pointeur grossier. Les applications Android et iOS natives ne sont pas faites.
- web/ n'existe plus : sf_net.js vit dans crates/sf-app/js/ (référencé par build.rs) et cargo xtask serve est supprimé ; cargo xtask web ne produit que sandfight.js et sandfight.wasm, et le test manuel passe par cargo xtask site puis bun run preview dans site/.
- Le build web utilise raylib en OpenGL ES 3.0 (feature opengl_es_30 de raylib, uniquement sur emscripten) avec -sMIN_WEBGL_VERSION=2 et -sMAX_WEBGL_VERSION=2, ce qui supprime l'avertissement NPOT de WebGL1 ; raylib-sys émet -lGLdispatch, absente d'emscripten, donc build.rs de sf-app fournit une archive vide libGLdispatch.a.
- Le ScriptProcessorNode déprécié reste : l'AudioWorklet de miniaudio exige MA_ENABLE_AUDIO_WORKLETS, -sAUDIO_WORKLET=1 et -sWASM_WORKERS=1, donc SharedArrayBuffer et les en-têtes COOP/COEP, impossibles à poser sur GitHub Pages.
- Héro : SandCanvas passe de setInterval à requestAnimationFrame avec pas fixe de 50 ms (3 pas de rattrapage au plus), arrêté hors écran ; le survol verse un filet de grains le long du segment entre deux positions (tracé de Bresenham), l'appui creuse un cratère de rayon 6 et replace une partie des cellules vidées au-dessus ; au plus 1200 grains (versés et apparus), parallaxe de 10 px par translate du canvas agrandi de 12 px de chaque côté ; avec prefers-reduced-motion, 120 pas puis plus rien (aucun écouteur, aucune parallaxe).
- SEO : titre, description, canonique, Open Graph et Twitter card viennent de site/src/lib/seo.ts (table par route, URL absolues bâties sur PUBLIC_SITE_URL) ; /play est en noindex, follow ; robots.txt et sitemap.xml sont des routes prérendues (URL absolues) ; JSON-LD VideoGame uniquement sur l'accueil ; manifest.webmanifest en plein écran paysage.
- Icônes : site/scripts/generate-icons.ts dessine favicon.ico, favicon-32.png, apple-touch-icon.png, icon-192.png et icon-512.png (sans dépendance, pixels agrandis au plus proche) à partir des rectangles de favicon.svg ; site/scripts/generate-og.ts capture static/og.png (1200x630) depuis une page servie avec CHROME_PATH. Les liens d'icône sont dans app.html pour que /play ne demande plus /favicon.ico à la racine du domaine.
- Performances : les deux graisses utilisées de Pixelify Sans (latin 400 et 700, woff2) sont préchargées sur l'accueil ; inlineStyleThreshold à 80000 insère la feuille de style (60 Ko) dans le HTML pour supprimer la ressource bloquant le rendu.
- Mobile : la boucle web relit la taille CSS du canvas à chaque frame, donc toute rotation ou barre d'adresse est suivie sans événement ; /play garde la taille CSS libre (aucun style inline) et réserve les zones sûres (env(safe-area-inset-*)) par du padding autour du canvas, pour que rien ne passe sous l'encoche.
- Mobile : sf_pointer_coarse (matchMedia pointer: coarse) indique un écran tactile ; ui_scale passe à 2 sur un écran tactile dont le plus petit côté fait au moins 340 px, et les lignes de menu et de réglages montent à 20 unités (40 px CSS à l'échelle 2). Le panneau de dessin et le bac à sable retombent à l'échelle 1 quand l'échelle 2 ne tient pas en hauteur.
- Menus : menu_plan.rs calcule la position de chaque ligne (hauteurs bouton, libellé, grand titre) ; la partie locale et le salon hôte passent en deux colonnes quand une seule ne tient pas en hauteur, la largeur des cellules est bornée à l'écran, et les tests vérifient 844x390, 740x360 et 667x375 à l'échelle 2.
- Réglages : le panneau est limité à la largeur de l'écran et les lignes tactiles font 20 unités.
- HUD : la bande des équipes s'arrête avant le chrono et le menu des armes reste sous le bouton Options de la manette tactile.
- Audio web : RaylibAudio n'est créé qu'une fois navigator.userActivation.hasBeenActive vrai (sf_user_gestured), ce qui supprime l'avertissement AudioContext ; les sons demandés avant sont ignorés. Le natif initialise l'audio au démarrage.

## Outillage et CI

- cargo xtask package produit sandfight-<os>-<arch>.tar.gz ou .zip ; release.yml tourne sur les tags v* ; cargo xtask ci inclut bun run verify du site, qui contrôle les types sans static/game comme en CI.
- Les plans, briefs et rapports de travail vivent dans .superpowers/, non versionné.
- Les actions officielles et softprops/action-gh-release sont sur les majeures qui déclarent node24 dans action.yml (checkout v7, configure-pages v6, upload-pages-artifact v5, deploy-pages v5, upload-artifact v7, action-gh-release v3) ; rust-cache v2 et setup-bun v2 y sont déjà.
