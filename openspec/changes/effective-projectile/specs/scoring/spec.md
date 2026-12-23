## MODIFIED Requirements

### Requirement: FR-SCO-006 Projectile-diameter override
The station SHALL score each shot, and calculate each correction, metric and drawing of a shot, with the effective projectile diameter: the session override, else the equipment override, else the discipline value, else the default of the target. The station SHALL ignore an override that is not a positive number.

Priority: M (Must) · Milestone: M1 · Ref: 07 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a camera shot is 8.3 mm from the centre of the 10 m air pistol target, once with the default 4.5 mm pellet and once with the session override 5.6 mm
- **THEN** the shot scores 9 with 4.5 mm and 10 with 5.6 mm, and the snapshot shows the projectile of each session

#### Scenario: Discipline projectile is used
- **WHEN** a session uses a discipline with a projectile diameter and no override
- **THEN** shots are scored with the discipline projectile diameter

#### Scenario: Override order
- **WHEN** a session override and an equipment override both exist
- **THEN** the session override wins over the equipment override, and the equipment override wins over the discipline value

#### Scenario: Correction with an override
- **WHEN** a session has the override 5.6 mm on the 10 m air pistol target, and the user corrects a shot at 9.3 mm to 8.3 mm (`crates/oosst-station/src/session_actor/tests_runtime.rs`)
- **THEN** the shot scores 10, and it keeps the score after a zero change of 0.01 mm

#### Scenario: Stored session with an override
- **WHEN** a stored session has the diameter 5.6 mm and a shot at 8.3 mm on the 10 m air pistol target (`crates/oosst-station/src/history/tests.rs`)
- **THEN** the recompute gives the score 10, the target in the session detail has 5.6 mm, and the metrics of the read and of the recompute are equal

### Requirement: FR-SCO-009 Automatic rescoring after recalibration or scoring-model change
After a recalibration or a shot correction, the station SHALL rescore each moved shot with the core, derive the counted values, totals and metrics again, and write an audit entry. After a scoring-model change (`computed_with` differs from the core version), the station SHALL recompute each ended and recovered session. This includes a session that comes from an import or from a restored backup.

Priority: M (Must) · Milestone: M6 · Ref: 12 §4 · Origin: `docs/archive/04-functional-requirements.md`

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

#### Scenario: Sessions of another core version at the start
- **WHEN** the station starts with a library whose sessions have another `computed_with` (`crates/oosst-station/src/history/tests.rs`)
- **THEN** each ended and recovered session gets the current core version in `computed_with`, and the time and the position of each shot stay the same

#### Scenario: An imported session of another core version
- **WHEN** the user imports a session file with `computed_with` `0.0.0-older` and a stored score of 5.0 that the current core scores 10.9, and then imports it again as "Copy" and as "Replace" (`crates/oosst-station/src/history/tests_import.rs`)
- **THEN** after each answer, History shows 10.9 for the session, `computed_with` is the core version, and one `rescore` audit entry is stored

#### Scenario: A restored backup of another core version
- **WHEN** the user restores a backup whose session has `computed_with` `0.0.0-older` (`crates/oosst-station/src/history/tests_import.rs`)
- **THEN** the station recomputes the session without a new start, and History shows the score of the current core

#### Scenario: Correction after a target swap
- **WHEN** a session has a shot at 40 mm on the 25 m precision face and a shot at 40 mm on the 25 m rapid-fire face, and the user corrects the last shot by 0.1 mm for the complete session (`crates/oosst-station/src/session_actor/tests_runtime.rs`)
- **THEN** the first shot keeps the score 9 and the second shot keeps the score 10
