# Décisions prises pendant l'implémentation

## Assets (feat/assets)

- Ruling: the three plans (sim, net, assets) run at the same time in separate worktrees under .worktrees/ on disjoint paths - the user asked for several subagents and non-stop progress, and the plans share no files - if wrong, merge conflicts limited to Cargo.lock.
- Ruling: one implementer per batch of tasks (TDD and one commit per task inside the batch), one task review per batch with every task brief of the batch - tasks of a batch share interfaces tightly and the dispatch overhead drops - if wrong, review diffs are larger.
- Ruling: once a branch is complete and its final review is clean, the controller merges it into main locally without asking - the user asked to set up git and to keep looping without stopping; nothing is ever pushed - if wrong, a local revert.
- Batch A review: Approved (reviewer a6d23cd0a80b6d578). Cannot-verify resolved: png and proptest are root workspace dependencies; controller viewed palette.png (coherent ramps, distinct team colors); sounds not auditioned (no audio output available to agents) - Ruling: accept, revisit during the polish phase.
- Ruling: the icon rasterizer keeps its half-pixel shift and alpha >= 96 ink threshold instead of the literal 128 - with the literal rule 1 px strokes at scale 2/3 fall between pixels and outlines break, and the controller checked the icon contact sheet (all 50 icons legible) - if wrong, two constants to change back.
- Ruling: small art imperfections (volume-x stray pixel, six-lobed settings cog, tiny spark/grenade/mine sprites, plain rock wall and mine cards) are deferred to the polish phase - the contact sheets read well at game scale - if wrong, cosmetic rework later.

## Réseau (feat/net-core)

- Ruling: the three plans (sim, net, assets) run at the same time in separate worktrees under .worktrees/ on disjoint paths - the user asked for several subagents and non-stop progress, and the plans share no files - if wrong, merge conflicts limited to Cargo.lock.
- Ruling: one implementer per batch of tasks (TDD and one commit per task inside the batch), one task review per batch with every task brief of the batch - tasks of a batch share interfaces tightly and the dispatch overhead drops - if wrong, review diffs are larger.
- Ruling: once a branch is complete and its final review is clean, the controller merges it into main locally without asking - the user asked to set up git and to keep looping without stopping; nothing is ever pushed - if wrong, a local revert.
- Ruling: commit trailers may name the model that actually wrote the commit (Sonnet or Opus) - truthful attribution beats the plan text - if wrong, cosmetic only.
- Ruling: Tasks 4-5 amended in the plan on main (commit c16735c) from docs/research/webrtc.md measurements - the cloud closes senders of non-PeerJS payloads, keeps no queue, ignores the key and never relays client LEAVE - so SignalPayload is the PeerJS OFFER/ANSWER shape with our data in metadata, Reject and Candidate sending are dropped, sf-signal copies the cloud (no queue, immediate EXPIRE, 403/400 handshake refusals, 1009 above 20000 bytes, optional strict schema) - if wrong, the client breaks against stock peerjs-server only (not used).
- Ruling: final whole-branch review not completed (interrupted by the usage limit); merged on per-batch approvals plus green tests and clippy; deferred minors (WS max message size and handshake timeout in sf-signal, lenient CANDIDATE schema, binary frames read as lossy text, unbounded outbox, Failed to Open on a later OPEN, missing frame-limit boundary tests) stay open for the session plan - if wrong, hardening work before public use of sf-signal.

## Simulation (feat/sim-core)

- Ruling: the three plans (sim, net, assets) run at the same time in separate worktrees under .worktrees/ on disjoint paths - the user asked for several subagents and non-stop progress, and the plans share no files - if wrong, merge conflicts limited to Cargo.lock.
- Ruling: one implementer per batch of tasks (TDD and one commit per task inside the batch), one task review per batch with every task brief of the batch - tasks of a batch share interfaces tightly and the dispatch overhead drops - if wrong, review diffs are larger.
- Ruling: once a branch is complete and its final review is clean, the controller merges it into main locally without asking - the user asked to set up git and to keep looping without stopping; nothing is ever pushed - if wrong, a local revert.
- Ruling: partially filled liquid rows keep flowing forever under the Task 7 rule (surface shimmer), so Task 9 calm_scene must fill its basin rows exactly and the game Settle phase relies on its tick cap - the Task 7 rule is the plan text and its tests pass - if wrong, Settle always lasts its cap and liquid surface chunks stay awake (CPU), to revisit with a damping rule in the perf phase.
- Ruling: fire touching water always goes out and the water turns to steam with chance 1/4; is_settled also requires an empty explosion queue - implementer reading of an ambiguous brief sentence, consistent with the reaction table - if wrong, a cosmetic reaction rate.
- Ruling: batch B minors 1, 2, 3, 4, 5 and 7 are folded into batch C as Task 8b (cleanups done first by the commit agent); minors 6, 8, 9 and 10 stay deferred to the final review - they are cheap now and 1 and 7 guard Tasks 10, 11 and 13 - if wrong, a small refactor commit to revert.
- Ruling: no separate final whole-branch review for sim-core (batches A and B had independent reviews, batch C controller checks) - if wrong, latent issues surface in game-core integration.


## Application web et règles de combat (2026-12-14)

- feat/app-web fusionnée (8359a30) : bac à sable raylib natif et web, police pixel, icônes Lucide, sons, CI GitHub et xtask. Contrôle navigateur fait par la session principale (Playwright) : rendu, peinture, overlay F3 à 60 images/s.
- feat/game-core fusionnée (c5353ca) : réglages, zones, physique des unités, projectiles, déroulé du combat, manches, checksum et sauvegarde.
- Ruling : pas de revue finale de branche séparée pour ces deux plans ; contrôles du chef (règles de commentaires et ASCII, tests, clippy, fmt, CI locale 337 tests) - coût si faux : défauts trouvés plus tard en phase d'audit.
- Ruling : borne fall_damage_thresholds 30..=33 (mesure 32) car la discrétisation en ticks change vel.y à l'impact ; règle inchangée.
- Ruling : STATS_SIZE 150x76 ; GridView::invalidate après chargement et effacement.
- Mineurs ouverts : libellé "Poudre noire" qui déborde à l'échelle 1, "Animée" tronqué, avertissement de manifeste postcard, dépendance sf-session inutilisée dans sf-app, favicon absent.

## Armes, bots, session, transports et partie locale (2026-12-15)

- feat/ui-polish fusionnée : panneau de 176 px, libellés tenus dans leurs boutons, favicon vide.
- feat/arsenal fusionnée : 14 armes, mines, caisses, mort subite (SAVE_VERSION 2). Ruling : un tick qui porte SelectWeapon ne tire jamais une arme à l'appui.
- feat/bots fusionnée : bots Facile, Moyen, Difficile (planif. médiane 1,10 ms). Ruling : le repli s'éloigne de l'ennemi le plus proche.
- feat/session fusionnée : lobby, construction, lockstep cadencé par l'hôte, resynchronisation, départs. Rulings : corrupt_for_test désynchronise par un pas local de plus ; un forfait avant l'apparition des unités attend la phase Drop.
- feat/rtc fusionnée : coeur de connexion sans I/O, RtcTransport, backend natif webrtc 0.21.3 (hôte et 2 joueurs connectés en 1,26 s en local), backend navigateur web/sf_net.js. Rulings : la version des métadonnées est vérifiée par sf-session et non par le coeur ; bind UDP 0.0.0.0:0.
- feat/local-match fusionnée : menu, réglages, construction à tour de rôle, combat complet, fins de manche et de partie. Contrôle navigateur du chef. Défaut trouvé : GuiToggle de raygui ne renvoie jamais sa valeur, donc aucun toggle ne réagissait ; corrigé par le helper toggled(). Ruling : le menu d'armes bascule au relâchement du clic droit sans glisser (moins de 4 px).
- Ruling : le test de partie à deux bots ne tourne qu'en release (trop lent en debug).
- Mineurs ouverts : l'arme choisie reste celle du tour précédent pour l'équipe suivante ; motif du brouillard de construction chargé ; dépendances inutilisées (getrandom, postcard, objc2-foundation).

## Escape, site web et installation (2026-12-15, plan 12)

- fix/escape-latch fusionnée : la pause ne restait affichée qu'une frame. Cause : raylib ne met à jour le clavier que dans EndDrawing (rcore.c:927), et les écrans qui renvoyaient Pause sans dessiner laissaient Escape "pressé" pour la frame suivante. Correctif : EscapeLatch lu une fois par frame (is_key_down) et blank_frame avant chaque retour anticipé.
- feat/site fusionnée : site/ SvelteKit 3 (bun, Svelte 5, Tailwind 4, daisyUI 5, thème sandfight, Pixelify Sans, @lucide/svelte), adapter-static. Accueil avec Hero (fond de sable animé, Jouer en plein écran puis /play) et section Installer ; /play embarque le wasm depuis /game/ ; /sh et /ps servent les scripts d'installation.
- Ruling : les liens d'invitation web deviennent https://<site>/play#join=... (page_base = origin + pathname) ; l'accueil redirige un #join= vers /play.
- Ruling : SvelteKit 3 n'a plus $env/static/public ni $lib : variables PUBLIC_SITE_URL et PUBLIC_GITHUB_REPO déclarées dans site/src/env.ts, alias #lib/.
- Ruling : dépôt par défaut julesgrc0/sandfight et site https://sandfight.app tant qu'aucun remote n'existe ; modifiables par variables d'environnement au build.
- feat/site-tooling fusionnée : cargo xtask package (archives sandfight-<os>-<arch>.tar.gz ou .zip), cargo xtask site, release.yml sur tag v*, job site dans ci.yml.
- fix/web-polish fusionnée : le canvas suit sa taille CSS à chaque frame (resize_target) ; les scripts d'installation ne remplacent que les fichiers de l'archive.
- Hébergement : /play est généré en play.html et /sh, /ps sans extension ; l'hébergeur doit servir /play -> play.html et /sh, /ps en text/plain.
- Ouverts : install.ps1 jamais exécuté ; workflows non validés par actionlint ; pause en combat vérifiée par le raisonnement et les tests, Escape vérifié dans le navigateur sur Bac à sable seulement ; espace vide entre les cartes et le footer.

## GitHub Pages et téléchargements directs (2026-12-15, plan 13)

- feat/pages fusionnée : site/ déployé sur GitHub Pages par pages.yml (push sur main, workflow_dispatch, workflow_call) ; release.yml appelle pages.yml après l'envoi des archives, car une release créée avec GITHUB_TOKEN ne déclenche aucun autre workflow.
- Ruling : paths.base lu depuis BASE_PATH (fourni par actions/configure-pages) ; static/.nojekyll pour que Pages serve _app.
- Ruling : script Windows servi en /ps.txt (Pages déduit le type MIME de l'extension ; un fichier sans extension part en octet-stream).
- Ruling : la dernière release est lue au build dans +page.server.ts (jeton GITHUB_TOKEN côté build uniquement) ; sans release, les liens pointent vers releases/latest/download.
- Contrôle du chef (Playwright, build servi sous /sandfight) : aucune requête en erreur hormis /favicon.ico à la racine du domaine, commande et liens de téléchargement corrects, Jouer mène à /sandfight/play, canvas 1440x900 sans étirement. Captures lues par l'explorateur.
- Réglage manuel requis : Settings > Pages > Source = GitHub Actions.
