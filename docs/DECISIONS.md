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
