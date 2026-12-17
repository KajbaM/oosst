# Tasks

Each task group is one pull request of a stack (≤ ~800 changed lines).

## 1. Core

- [x] 1.1 Write the tests first: the scenarios "No fingerprint", "One fingerprint", "Two fingerprints", "Deterministic label" and "Fire mode of the equipment profile" of FR-SHOT-015 (`crates/oosst-core/src/audio/classify_tests.rs`). Then add `FireKind`, `audio::classify` and the gun-type map. Verify: `cargo xtask ci` passes; the WASM build passes (A1).
- [x] 1.2 Write the tests first: the scenarios of FR-SHOT-004 (one gate set, new defaults, G7 `skipped` for dry and air candidates), "G6 with fingerprints" of FR-SHOT-015 and "Core shot time" of FR-SHOT-007 with the delay of the fire kind. Then change the settings `shot.*`, the gate function, the delay and `audio::what_if`. Set G6 on in the tests that need it (the fingerprint test of NFR-ACC-007). AT-SHOT-09 and AT-SHOT-10 use a live `cartridge` shot with the default gates. Set `shot.untaught_fire_kind` `dry` in the tests of dry shots that need the dry delay. Verify: `cargo xtask ci` passes.
- [x] 1.3 Write the tests first: "Stored gate settings are converted" and "Stored delays are converted" for each row of design.md decision 6. Then add `settings::migrate_shot`. Verify: `cargo xtask ci` passes.

## 2. Station

- [x] 2.1 Write the tests first: "Behaviour matches the referenced specification" of FR-SHOT-007, "Fire mode comes from the session" of FR-SHOT-004, "Session fire mode" of FR-SHOT-015 and the E2E-14 scenario of FR-SHOT-010. Then label each candidate in the decision thread, add `fire_mode` to each shot, and derive the session fire mode. Verify: `cargo xtask ci` passes; run `oosst-station replay` on `testdata/golden`, and stop and ask the project owner if the result changes.
- [x] 2.2 Write the tests first: the scenarios "Training from accepted shots", "Too few samples" and "Fingerprint per equipment profile" of FR-SHOT-005. Then add the teach-run routes and remove `POST /api/v1/audio/fingerprint`. Verify: `cargo xtask ci` passes.
- [x] 2.3 Write the tests first: the migration of the app file, an equipment layer, an import, the fingerprints and an older session ("Stored fingerprints are converted", "Labels in History and older sessions", "Older session with one delay"). Then add the database migration, the settings file schema v2 with the v1 copy, and the logs. Verify: `cargo xtask ci` passes; a library of the 0.8.5 release opens without loss.
- [x] 2.4 Write the tests first: "Refused setup creates no session" of FR-SES-001, `fire_mode` in `POST /api/v1/audio/start` gives 400, "Delay of one fire kind" and "Refused requests" of FR-PAR-014, and `dry_shots` of the progress entries. Then change the routes. Verify: `cargo xtask ci` passes.

## 3. UI

- [x] 3.1 Write the tests first: the scenarios of FR-SET-003 and "Plain names in the advanced mode" of FR-SHOT-004 (`web/e2e/audio.spec.ts`). Then remove the fire mode select, add the teach buttons and the fire kind before teaching, and show the gates with plain names in the advanced mode. Regenerate the settings schema. Verify: `cargo xtask web` and the full e2e suite pass.
- [x] 3.2 Write the tests first: the New session dialog has no fire mode field, "History control" of FR-PAR-014, the sound log shows the fire kind and the similarities, and "Gun type gives the live fire mode" of FR-PRO-002. Then change these views. Verify: `cargo xtask web` and the full e2e suite pass.

## 4. Documents and close

- [ ] 4.1 Update docs/design 09 §5, §5.1, a new §5.1b, §5.1a, §6.1 and §10, 13 §4 and §7.2, 16 §4, 17 §4, 19 §4, appendix A, and docs/21 (close Q-SHOT-5, Q-SHOT-8 and the decided part of Q-SHOT-9; update Q-SHOT-10 and Q-SHOT-11 with the answers of the project owner).
- [ ] 4.2 Update `docs/user/` and the Sound screenshots, and the CHANGELOG. Archive the change, then delete its archive folder.
