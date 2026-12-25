## MODIFIED Requirements

### Requirement: FR-CAL-011 Last-shot correction by clicking the true or desired position
A last-shot correction SHALL set Z_new = Z_old + (p_click − p_last), move the shots in its scope (`from_shot` default, `series`, `session`) by Δ and rescore them. In History, the correction of an ended session SHALL store a `last_shot` version for each version in scope, recompute the scores, write an audit entry and keep the live calibration.

Priority: M (Must) · Milestone: M5 · Ref: 10 §6.6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the last shot is at (3, −1) mm, the click is at (0, 0) mm and Z_old is (0.5, 0.5) mm (AT-CAL-05, `crates/oosst-core/src/correction.rs`)
- **THEN** Z_new is (−2.5, 1.5) mm, Δ is (−3, +1) mm, and the moved shot at (0, 0) mm scores 109 tenths

#### Scenario: Correct an ended session from History
- **WHEN** the user corrects a shot of an ended session in History with scope whole session
- **THEN** a new calibration version is stored, every shot of the session moves by the same delta, scores are recomputed and an audit entry is written

#### Scenario: Live correction scopes
- **WHEN** a live session has 3 shots at (3, −1) mm and the user moves the last shot to (0, 0) mm with scope `from_shot` (`crates/oosst-station/src/session_actor/tests.rs`)
- **THEN** only shot 3 and its samples move and score 109 tenths, shot 2 keeps 105 tenths, later aims move by (−3, +1) mm, scope `session` moves every shot, and a non-finite click is refused

#### Scenario: Ended session numbers
- **WHEN** a click moves shot 12 of an ended session of 12 shots by −1 mm in x with scope `session` (`crates/oosst-station/src/history/correction.rs`)
- **THEN** one `last_shot` version with the old version as parent and zero (−0.5, 0) mm is stored, every shot is at x 0 with 109 tenths, the total is 12 × 109 tenths, and the current version of the profile does not change

#### Scenario: Running session is corrected only in Live
- **WHEN** a client sends `POST /api/v1/sessions/{id}/correct-shot` for a running session (`web/e2e/live.spec.ts`)
- **THEN** the station refuses the request with 409

#### Scenario: Deleted and excluded shots and rejected sounds
- **WHEN** a session has a counted, an excluded and a deleted shot and a rejected sound at 12 mm, and the user corrects the last counted shot to 2 mm for the complete session (`crates/oosst-station/src/session_actor/tests_runtime.rs`)
- **THEN** each shot moves to 2 mm and keeps its status, and after include, restore and promote the four shots are at 2 mm with the score 10

#### Scenario: Uncounted shots of a stored session
- **WHEN** the user corrects shot 4 of an ended session, and shot 5 is excluded and shot 6 is deleted (`crates/oosst-station/src/history/correction.rs`)
- **THEN** the shots 5 and 6 move by the same distance and keep their status

#### Scenario: The correction is for the shot that the user sees
- **WHEN** the last shot is excluded and the user selects "Adjust last shot" (`web/e2e/calibrationPanel.spec.ts`)
- **THEN** the correction is for the last shot that counts
- **AND WHEN** another shot is the last one when the station gets the request
- **THEN** the station refuses the request, and no shot and no zero changes

#### Scenario: Zero outside the range of the settings
- **WHEN** a last-shot correction or a manual change gives a zero outside the range of `calibration.zero_mm` (±500 mm)
- **THEN** the station refuses the correction, and no shot and no zero changes

#### Scenario: Many corrections of one session
- **WHEN** the user corrects a stored session eight times with the scope `session`, or a running session gets eight retroactive corrections (`crates/oosst-station/src/history/tests_derive.rs`)
- **THEN** each correction adds one calibration version and one version event, because it copies only the version in force at each time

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
