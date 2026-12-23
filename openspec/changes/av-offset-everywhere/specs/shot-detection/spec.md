## MODIFIED Requirements

### Requirement: FR-SHOT-007 Shot time = onset + A/V offset + per-fire-kind delay
The station SHALL compute the shot time as `t_shot = t_onset + av_offset_us + shot.delay_us[fire_kind]` with the core function `shot_time_us`, where the fire kind (`dry` or `live`) is the label of the candidate (FR-SHOT-015). The A/V offset SHALL be the same for all targets of the equipment profile and camera, in their calibration versions and in the app setting.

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

#### Scenario: One offset for all targets
- **WHEN** an older station stored an offset of 12 ms for one target and 0 for another target, the station starts, the user writes 5 ms and then 0 in the settings, and then accepts a tap test of 9 ms (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** both targets and the setting have 12 ms, then 5 ms, 0 and 9 ms, the other values of the versions stay, and a second start stores no version
