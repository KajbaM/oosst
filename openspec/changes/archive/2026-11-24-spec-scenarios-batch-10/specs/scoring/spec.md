## MODIFIED Requirements

### Requirement: FR-SCO-009 Automatic rescoring after recalibration or scoring-model change
After a recalibration or a shot correction, the station SHALL rescore each moved shot with the core, derive the counted values, totals and metrics again, and write an audit entry. After a scoring-model change (`computed_with` differs from the core version), the station SHALL recompute each ended and recovered session.

Priority: M (Must) · Milestone: M6 · Ref: 12 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user corrects shot 12 of an ended session of 12 shots (1 mm right, 10.8 each) with the scope "session" (`crates/oosst-station/src/history/correction.rs`)
- **THEN** the recompute changes 12 shots, each shot is at x 0 mm with 10.9 and the new `last_shot` version, the session total is 12 × 10.9, and one `recalibrate` audit entry has the scope and the delta

#### Scenario: The recompute job rescores with the current core
- **WHEN** the recompute job runs on an ended session with a stored score of 5.0 that the current core scores 10.9 (`crates/oosst-station/src/history/tests.rs`)
- **THEN** shot 1 changes, its score and counted value are 10.9, the practice total is 10.9, `computed_with` is the core version, one `rescore` audit entry is stored, a second run changes nothing, and an active session is refused

#### Scenario: A recalibration recomputes the shots in scope
- **WHEN** the user changes the scale from 2 to 4 px/mm or the roll by 10° for the series of shot 12 (`crates/oosst-station/src/history/recalibration.rs`, AT-CAL-07)
- **THEN** shots 11 and 12 and their samples move to the positions of the new parameters with the new `manual` version, shots 1 to 10 and their samples stay, and one `recalibrate` audit entry is stored

#### Scenario: A live correction rescores the shots in scope
- **WHEN** the user moves the last of 3 live shots from (3, −1) to (0, 0) with the scope "from shot" (`crates/oosst-station/src/session_actor/tests.rs`)
- **THEN** shot 3 has 10.9, shot 2 stays at x 3 mm with 10.5, and the actor publishes a `correction` event
