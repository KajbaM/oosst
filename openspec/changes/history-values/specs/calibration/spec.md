## MODIFIED Requirements

### Requirement: FR-CAL-014 Retroactive application scope
A zero change SHALL apply with scope `from_now` (default), `series` or `session`, and SHALL translate and rescore the shots and samples in scope. A change of the scale, roll, orientation or version of a stored session SHALL recompute the samples in scope from the raw detections. A session without raw detections SHALL allow only a zero correction. Each change SHALL write an audit entry.

Priority: M (Must) · Milestone: M6 · Ref: 10 §6.7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core plans a zero change of +0.5 mm in x after 13 shots in series of 10 (`crates/oosst-core/src/correction.rs`)
- **THEN** `from_now` moves no recorded shot and the samples from the cut-off time, `series` starts at shot 11, `series` after 10 shots moves only samples from the cut-off time, and `session` starts at shot 1

#### Scenario: Current-series scope recomputes from raw detections
- **WHEN** the scale or roll changes with scope current series
- **THEN** every shot and trace sample of the current series is recomputed from the stored raw detections, earlier series stay unchanged and an audit entry is written (AT-CAL-07)

#### Scenario: Restore a previous version
- **WHEN** the user applies the previous calibration version with scope whole session
- **THEN** positions and scores are equal to the values before the change

#### Scenario: Scale and roll numbers (AT-CAL-07)
- **WHEN** the scale of shot 12 of an ended session changes from 2 to 4 px/mm, or the roll changes to 10°, with scope `series` (`crates/oosst-station/src/history/recalibration.rs`)
- **THEN** shots 11 and 12 and their samples get half of their positions, or the positions turned by −10°, within 0.00001 mm, shots 1 to 10 do not change, and one `manual` version and one audit entry are stored

#### Scenario: Inverse recalibration restores the scores
- **WHEN** random raw shots are recomputed with a new zero and roll in any scope, and then with the old transform (`crates/oosst-core/src/geometry/properties.rs`)
- **THEN** shots out of scope do not change, and the positions and scores are equal to the original values

#### Scenario: Session without raw detections
- **WHEN** the user applies a roll of 2° in History to a session without raw detections (`web/e2e/recalibrate.spec.ts`)
- **THEN** the panel states that only a zero correction is possible, and the station refuses the request with 409

#### Scenario: Scope with a promoted shot
- **WHEN** a session has a promoted shot between the shots 4 and 5, and the user corrects the last shot with the scope `from_shot`
- **THEN** only the last shot moves, and a correction of the promoted shot moves the promoted shot and each shot after it in time

#### Scenario: Many restores of one session
- **WHEN** the user restores an earlier version four times for a session with version events at two times (`crates/oosst-station/src/history/recalibration.rs`)
- **THEN** each restore adds two version events, one for each time

#### Scenario: Zero change that is not stored
- **WHEN** the library refuses the write of a zero change with the scope `session` (`crates/oosst-station/src/session_actor/tests_outbox.rs`)
- **THEN** the client gets the error, the shots, the zero and the samples have their former values, and the next write stores the samples at their former place

#### Scenario: Zero changes at the same time
- **WHEN** four devices nudge the zero of a camera session by 0.5 mm to the right at the same time (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the session has four corrections of 0.5 mm, and the stored zero is 2 mm further to the right

#### Scenario: Promotion after a correction in History
- **WHEN** the user ends a session with a rejected sound at (1, 1) mm, corrects the session in History by (0.5, −0.25) mm with the scope `session`, and promotes the sound (`crates/oosst-station/src/session_actor/tests_live_metrics.rs`)
- **THEN** the new shot is at (1.5, 0.75) mm

#### Scenario: Restore in a session with a target swap
- **WHEN** a session has shots 1 to 5 on one target face and shots 6 to 12 on a second face, and the user restores a version of the first face with the scope `session` (`crates/oosst-station/src/history/recalibration.rs`)
- **THEN** the shots 1 to 5 use the restored version, and the shots 6 to 12 and their samples do not change
- **AND** a restore of that version from shot 8 is refused, because the scope has no sample of the first face

#### Scenario: Excluded shot selected
- **WHEN** the user opens the recalibration in History while an excluded shot is selected (`web/e2e/recalibrate.spec.ts`)
- **THEN** the panel shows the last valid shot, the request has no `shot_number` of the excluded shot, and the station accepts the recalibration
