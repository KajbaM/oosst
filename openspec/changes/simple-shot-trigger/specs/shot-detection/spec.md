## RENAMED Requirements
- FROM: `### Requirement: FR-SHOT-004 Gates G1–G7 per fire mode`
- TO: `### Requirement: FR-SHOT-004 Gates G1–G7 with plain names`
- FROM: `### Requirement: FR-SHOT-005 "Learn my shot" fingerprint training and similarity scoring`
- TO: `### Requirement: FR-SHOT-005 Teach a live shot and a dry shot (fingerprints)`
- FROM: `### Requirement: FR-SHOT-007 Shot time = onset + A/V offset + per-fire-mode delay`
- TO: `### Requirement: FR-SHOT-007 Shot time = onset + A/V offset + per-fire-kind delay`

## MODIFIED Requirements

### Requirement: FR-SHOT-004 Gates G1–G7 with plain names
The core gate function SHALL decide each candidate with the stages G1 to G7 in order. Each stage SHALL have one switch `shot.gates.<name>` (default: G1 to G5 and G7 on, G6 off). G7 SHALL check only a live candidate with the fire mode `cartridge`. The decision SHALL keep the status of every stage and SHALL record the first failing enabled stage as the rejection reason. Audio presets SHALL force their stages on.

Priority: M (Must) · Milestone: M3/M4 · Ref: 09 §5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a candidate with a rise of 6 ms arrives while the session is paused and the aim is not on the target, with the default gates
- **THEN** the reason is `paused`, the statuses of G2 and G4 are also `fail`, and with `shot.gates.session` off the reason is `rise` with a detail that contains "Rise 6.00 ms"

#### Scenario: Clean shot
- **WHEN** a clean candidate labelled `dry` at −10 dBFS arrives with the default gates, without accepted shots, and then a clean candidate labelled `live` with the fire mode `air`
- **THEN** each is accepted with the statuses `pass` for G1 to G4, `skipped` for G5 (fewer than 3 accepted shots), `off` for G6 and `skipped` for G7

#### Scenario: Synthetic acceptance tests
- **WHEN** the station decider with the default gates gets a click with less than 300 ms of tracking (AT-SHOT-03), a click 120 ms after an accepted shot (AT-SHOT-05), and a click 15 dB below the median of the accepted shots after three accepted shots (AT-SHOT-04)
- **THEN** the reasons are `not_aiming`, `refractory` and `relative_level`; with `shot.gates.aiming` and `shot.gates.relative_level` off only the click after 120 ms is rejected (`refractory`)

#### Scenario: Relative level margin
- **WHEN** the median `peak_db` of the last 5 accepted shots is −10.5 dBFS with the default gates
- **THEN** a candidate 14.5 dB below the median is rejected with `relative_level`, a candidate 11 dB below is accepted (margin 12 dB), and with `shot.gates.relative_level` off the first candidate is accepted

#### Scenario: Motion confirmation G7
- **WHEN** with the default gates a candidate labelled `live` with the fire mode `cartridge` has a steady aim (AT-SHOT-09), the target leaves the frame 8 ms after the shot (AT-SHOT-10), or a raw detection jumps faster than 300 mm/s in the confirmation window; and a `dry` candidate and a `live` candidate with the fire mode `air` have a steady aim
- **THEN** the first is rejected with `no_recoil` and G7 `fail`, the next two are accepted with G7 `pass`, the dry and the air candidates are accepted with G7 `skipped`, and with `shot.gates.recoil` off the first is accepted with G7 `off`

#### Scenario: Presets
- **WHEN** the user selects the `ultra_sensitive` preset, then `live_cartridge`, then `standard`
- **THEN** `ultra_sensitive` forces G4 and G6 on and writes −50 dBFS, 12 dB and 5 ms, `live_cartridge` writes −20 dBFS, 800 ms and `shot.gates.recoil` on, and `standard` restores the default audio and shot settings

#### Scenario: Fire mode comes from the session
- **WHEN** a session with an `air_pistol` equipment profile has accepted shots labelled `dry` and `live` (`crates/oosst-station/src/session_actor/tests_sound.rs`)
- **THEN** each decision uses the one gate set `shot.gates.*`, each shot stores its own fire mode (`dry` or `air`), and the session stores the fire mode `mixed` (FR-SHOT-015)

#### Scenario: Stored gate settings are converted
- **WHEN** a stored settings document has `shot.gates.dry`, `shot.gates.air` and `shot.gates.cartridge`, the newest session of the library has the fire mode `air`, `shot.gates.air.G4` is true (the former and the new default), `shot.gates.air.G5` is false `shot.gates.air.G6` is true (the former default) and `shot.gates.cartridge.G7` is false (`crates/oosst-core/src/settings/tests.rs`, `crates/oosst-station/src/app_settings.rs`)
- **THEN** the document loads with `shot.gates.aiming` true (the default), `shot.gates.relative_level` false (kept) `shot.gates.fingerprint` false (the new default) and `shot.gates.recoil` false (from the `cartridge` set, whatever the source set is; a stored `true` keeps the default), the per-fire-mode keys are gone, and the station logs each converted key with the old and the new value; without a session the `dry` set is the source

#### Scenario: Plain names in the advanced mode
- **WHEN** the browser is in the simple mode, then in the advanced mode, and opens Settings → Sound (`web/e2e/audio.spec.ts`)
- **THEN** the simple mode shows no gate switch, and the gates G1 to G5 still apply; the advanced mode shows seven switches with plain names, for example "Gun aims at the target" for G4, and no switch label is a code such as "G4"

### Requirement: FR-SHOT-005 Teach a live shot and a dry shot (fingerprints)
The user SHALL teach a live shot and a dry shot. A teach run SHALL keep the candidates that pass G2 and G3, also outside a session, and SHALL train the fingerprint of that fire kind in the current equipment profile from the last 5 to 10. When a fingerprint exists, each sound event SHALL get a similarity in (0, 1] to each taught fire kind.

Priority: S (Should) · Milestone: M7 · Ref: 09 §5.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Training from accepted shots
- **WHEN** the user selects "Teach live shot", fires 7 shots outside a session and selects "Save" (`crates/oosst-station/src/fingerprint_tests.rs`, `web/e2e/audio.spec.ts`)
- **THEN** the station stores a template of per-feature mean and standard deviation for the fire kind `live` from the 7 samples, the 7 shots create no session shot, and the teach run ends

#### Scenario: Fingerprint per equipment profile
- **WHEN** the user trains a fingerprint with equipment profile A, then selects profile B
- **THEN** profile B has no fingerprint for that fire kind, and the label and G6 use the fingerprints of the current profile only

#### Scenario: Similarity on every event
- **WHEN** a fingerprint exists and a sound event is decided
- **THEN** the event has a similarity in (0, 1] for each taught fire kind, and the event log shows them

#### Scenario: Too few samples
- **WHEN** a teach run has 4 samples and the user selects "Save", or a second client starts a teach run while one is active
- **THEN** the station answers 409 with the reason, stores no fingerprint, and the UI shows "4 of 5 shots"

#### Scenario: Stored fingerprints are converted
- **WHEN** an `air_pistol` equipment profile has stored fingerprints for `dry`, `air` and `cartridge` (`crates/oosst-station/src/history/tests.rs`)
- **THEN** after the migration the profile has `dry` from `dry` and `live` from `air`, the `cartridge` template is kept under `retired` and is not used, and the station logs each moved and each retired template

### Requirement: FR-SHOT-007 Shot time = onset + A/V offset + per-fire-kind delay
The station SHALL compute the shot time as `t_shot = t_onset + av_offset_us + shot.delay_us[fire_kind]` with the core function `shot_time_us`, where the fire kind (`dry` or `live`) is the label of the candidate (FR-SHOT-015). The A/V offset SHALL come from the current calibration version of the session target, or from the app setting when the target has no version.

Priority: M (Must) · Milestone: M3 · Ref: 09 §6.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a candidate labelled `dry` arrives with `av_offset_us` 14 000, `shot.delay_us.dry` 1000 and `shot.delay_us.live` 3000, and then a candidate labelled `live`
- **THEN** the shots that the decider sends to the session actor are 15 000 µs ± 1 µs and 17 000 µs ± 1 µs after their onsets

#### Scenario: Core shot time
- **WHEN** `shot_time_us` gets an onset of 1 000 000 µs, an offset of 12 050 µs and a delay of −500 µs
- **THEN** the result is 1 011 550 µs, and an overflow saturates at `i64::MAX`

#### Scenario: Offset of the calibration version
- **WHEN** the session target gets a calibration version with an A/V offset of 9 ms while the app setting is 14 ms
- **THEN** later shots are 9000 µs ± 1 µs after their onset, and `t_shot_us` of the event is `onset_us` + 9000

#### Scenario: Stored delays are converted
- **WHEN** a stored settings document has `shot.delay_us.dry` 1000, `shot.delay_us.air` 2000 and `shot.delay_us.cartridge` 5000, and the current equipment profile is `pistol_22` (`crates/oosst-core/src/settings/tests.rs`)
- **THEN** the document loads with `shot.delay_us.dry` 1000 and `shot.delay_us.live` 5000, and the station logs each converted key; without an equipment profile `live` takes the `air` value

### Requirement: FR-SHOT-010 Sound event log with decisions, reasons and a waveform
The station SHALL log each decided sound candidate of a session with its decision, its reason code (docs/09 §5.3), its level, its fire kind, its similarities and its envelope from 250 ms before to 250 ms after the onset.

Priority: M (Must) · Milestone: M7 · Ref: 09 §5.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Decision with reason and features
- **WHEN** the station decides a sound candidate during a session
- **THEN** the `sound` message has the decision, the reason code of docs/09 §5.3, the level, the fire kind, the similarity of each taught fire kind and the envelope of 250 ms before to 250 ms after the onset

#### Scenario: E2E-14 neighbour shots and handling noise
- **WHEN** a simulator session with the default gates has own shots, a quieter neighbour shot and handling noise
- **THEN** only the own shots become shots, and the log shows each neighbour shot and each handling noise as rejected with its reason code of docs/09 §5.3, for example `relative_level` or `not_aiming`

## ADDED Requirements

### Requirement: FR-SHOT-015 Live or dry label of each shot
The core SHALL label each candidate `live` or `dry` (the fire kind) from its features and the fingerprints of the current equipment profile, with a deterministic rule. Without a fingerprint, the label SHALL be `shot.untaught_fire_kind` (default `live`). A live shot SHALL get the fire mode of the equipment profile, `air` or `cartridge`, or `air` without a profile.

Priority: S (Should) · Milestone: M9 · Ref: 09 §5.1b

#### Scenario: No fingerprint
- **WHEN** no fingerprint exists and a candidate is decided, first with the default settings and a `pistol_22` profile, then with the default settings and no equipment profile, then with `shot.untaught_fire_kind` `dry` (`crates/oosst-core/src/audio/classify_tests.rs`)
- **THEN** the first label is `live` with the fire mode `cartridge`, the second label is `live` with the fire mode `air`, and the third label is `dry` with the fire mode `dry`

#### Scenario: One fingerprint
- **WHEN** only the `live` fingerprint exists, `audio.fingerprint_min` is 0.6, and the similarities of two candidates are 0.8 and 0.4
- **THEN** the first label is `live` and the second label is `dry`

#### Scenario: Two fingerprints
- **WHEN** both fingerprints exist and a candidate has the similarities live 0.7 and dry 0.5, and another candidate has equal similarities
- **THEN** the first label is `live`, and the tie gives `dry`

#### Scenario: Deterministic label
- **WHEN** 1000 seeded random feature sets and fingerprints (`ChaCha8Rng`) go through the core label function twice, and through the what-if replay (`audio::what_if`)
- **THEN** each run gives the same labels, and the what-if replay gives the label of the live decision for the same fingerprints

#### Scenario: Fire mode of the equipment profile
- **WHEN** the core maps each gun type to the fire mode of a live shot
- **THEN** `air_pistol` and `air_rifle` give `air`, `pistol_22`, `rifle_22` and `pistol_cf` give `cartridge`, and `other` gives `air`

#### Scenario: Session fire mode
- **WHEN** a session has only dry shots, a session on a `rifle_22` profile has only live shots, a session has both, and a session has no accepted shot
- **THEN** the session fire modes are `dry`, `cartridge`, `mixed` and none

#### Scenario: G6 with fingerprints
- **WHEN** `shot.gates.fingerprint` is on, both fingerprints exist, a candidate has the best similarity 0.4 with `audio.fingerprint_min` 0.6, and no fingerprint exists for another candidate
- **THEN** the first candidate is rejected with `fingerprint`, and G6 is `skipped` for the second

#### Scenario: Labels in History and older sessions
- **WHEN** a session has 30 dry and 10 live shots, and an older session with the fire mode `air` has 20 shots without a stored label (`crates/oosst-station/src/history/tests.rs`)
- **THEN** the progress entries have `dry_shots` 30 and 0, the training volume counts 30 dry and 30 live shots, and the older session opens with each shot labelled `air`
