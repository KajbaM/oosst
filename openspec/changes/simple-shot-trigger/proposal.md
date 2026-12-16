## Why
The Sound page has a fire mode select (`dry`, `air`, `cartridge`) next to the input device, seven gate switches G1 to G7 for each fire mode (FR-SHOT-004), a fingerprint for each fire mode (FR-SHOT-005) and a shot delay for each fire mode (FR-SHOT-007). The project owner found this confusing in a UI review on 2026-12-16:

- The user must select the fire mode before each session, and the session has one fire mode, also when the shooter mixes dry and live shots.
- The labels "G1" to "G7" do not tell what a gate does.
- 21 gate switches and 3 delays show in the simple mode.

The project owner decided on 2026-12-16:
1. The default shot trigger is a sound over the threshold during a session, plus the refractory time. The aiming gate (G4) and the relative-level gate (G5) also stay on by default (answer to Q-SHOT-8).
2. The user can teach a live shot and a dry shot. Then the station labels each shot live or dry by itself. Before the user teaches, each shot counts as live (answer to Q-SHOT-9).
3. Air or cartridge is a fixed property of the equipment profile.
4. G1 to G7 go to the advanced mode, with plain names.
5. Existing data stays readable.

## What Changes
- **Default gates.** One gate set, no longer one per fire mode. New keys `shot.gates.session`, `level`, `refractory`, `aiming`, `relative_level`, `fingerprint` and `recoil` (G1 to G7). Default: G1 to G5 and G7 on, G6 off (G4 and G5 decided 2026-12-16, docs/21 Q-SHOT-8; G7 keeps the behaviour of today for cartridge shots). All gate switches are advanced settings with plain names. The simple mode hides them, and G4 and G5 still apply there. The decision protocol and the stored sound events keep the codes G1 to G7 and the reason codes.
- **Fire kind.** New requirement FR-SHOT-015. The core labels each candidate `live` or `dry` (the fire kind) from its features and the fingerprints of the current equipment profile. The rule is deterministic and pure (A1, A2, A15):
  - no fingerprint: the label is `shot.untaught_fire_kind` (default `live`, decided 2026-12-16);
  - one fingerprint: its fire kind when the similarity is at least `audio.fingerprint_min`, else the other fire kind;
  - two fingerprints: the fire kind with the higher similarity; a tie gives `dry`.
- **Fire mode of a shot.** A dry shot has the fire mode `dry`. A live shot has the fire mode of the equipment profile (`air` without a profile): `air` for the gun types `air_pistol` and `air_rifle`, `cartridge` for `pistol_22`, `rifle_22` and `pistol_cf`, and `air` for `other` (docs/21 Q-SHOT-10). The session fire mode is derived: `dry`, `air`, `cartridge` or the new value `mixed`.
- **Teach.** "Teach live shot" and "Teach dry shot" replace "Learn my shot" per fire mode. A teach run keeps the candidates that pass G2 and G3, also outside a session, and trains from the last 5 to 10. Fingerprints are stored per equipment profile and fire kind (`dry`, `live`).
- **Delays.** `shot.delay_us.dry` and `shot.delay_us.live` replace the three delays. FR-PAR-014 changes the delay of a stored session for one fire kind or for all audio shots.
- **G6 and G7.** G6 (advanced, off) rejects a candidate whose best similarity is below `audio.fingerprint_min`. G7 (advanced, on) checks only a live candidate with the fire mode `cartridge`; it is `skipped` for a dry candidate and for an `air` candidate.
- **Removed inputs.** The fire mode select of the Sound page and of the New session dialog. A request with `fire_mode` to `POST /api/v1/session` or `POST /api/v1/audio/start` gets 400 `invalid_args` that names the removed field (A10).
- **Migration (A12).** Stored settings, equipment profiles, fingerprints, imported settings and stored sessions convert as design.md, decision 6, tells. The station logs each converted key with the old and the new value.
- Update docs/design 09 §5, §5.1, §5.1a, §6.1 and §10, 13 §4 and §7.2, 16 §4, 17 §4, 19 §4, appendix A and docs/21 (close Q-SHOT-5; write the answers to Q-SHOT-8 to Q-SHOT-11).

Out of scope: a manual change of the fire kind of a stored shot (docs/21 Q-SHOT-11), new detection features, and a change of the onset detector.

## Impact
Requirements: FR-SHOT-004, FR-SHOT-005, FR-SHOT-007, FR-SHOT-010, FR-SET-003, FR-SES-001, FR-PRO-002, FR-PAR-014, NFR-ACC-007 (modified); FR-SHOT-015 (new). Code: `oosst-core` (settings `shot.*`, `audio::gates`, a new `audio::classify`, `audio::what_if`, the settings migration), `oosst-wasm`, the station (`shot_decision.rs`, `audio.rs`, the fingerprint routes, `session_api.rs`, `history/` schema and `delay.rs`, `app_settings.rs`, `settings_transfer.rs`), the generated settings schema, the Sound page, the New session dialog, the History delay input, the simulator scenarios, and the tests that rely on G4 or G5 by default. Stored data: a new `user_version` (shot `fire_mode` column, fingerprint keys) and the settings file schema `oosst.settings.v2`.
