## MODIFIED Requirements

### Requirement: FR-SHOT-004 Gates G1–G7 with plain names
The core SHALL decide each candidate with the stages G1 to G7 in order. Each stage SHALL have one switch `shot.gates.<name>` (default: G1 to G5 and G7 on, G6 off). G7 SHALL check only a live candidate with the fire mode `cartridge`. The decision SHALL keep each stage status, and the first failing enabled stage SHALL be the rejection reason. Audio presets SHALL force their stages on.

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

#### Scenario: Dry clicks after live shots
- **WHEN** 5 live shots at −2 dBFS are accepted, and then a dry click at −16 dBFS comes with a similarity of 0.9 to the taught dry shot, and then the same sound with a similarity of 0.2
- **THEN** the click is accepted with the status `skipped` for G5, and the other sound is rejected with `relative_level`; after 3 accepted dry clicks, a dry click at −29 dBFS is rejected with `relative_level`

#### Scenario: Another microphone in a session
- **WHEN** a session has 3 accepted shots at −3 dBFS from one microphone, the same microphone reconnects and gives a sound at −16 dBFS, and then another microphone gives a sound 100 ms after the last accepted shot, three shots near −16 dBFS and a sound at −29 dBFS (`crates/oosst-station/src/shot_decision.rs`)
- **THEN** the first sound is rejected with `relative_level`, the second with `refractory`, the three shots are accepted (G5 `skipped` for the first), and the last sound is rejected with `relative_level`
