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
