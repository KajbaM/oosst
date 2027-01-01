# Scoring Specification

## Purpose
Target definitions and scoring: integer and decimal scores in integer micrometres, the inner ten, totals, projectile overrides, rescoring and custom targets. Narrative, algorithm and test vectors: `docs/design/07-targets-and-scoring.md`.

## Requirements

### Requirement: FR-SCO-001 Load and validate target definitions (built-in JSON plus custom)
The core SHALL load each target definition, built-in or custom, in the format `oosst.target.v1`, and SHALL refuse a definition that breaks a validation rule of docs/07 §3 with an error that names the field.

Priority: M (Must) · Milestone: M1 · Ref: 07 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core loads the five built-in targets, and custom targets with ring scores that do not decrease, ring diameters that do not increase, a black diameter of 0 mm, the gauging `sideways`, a projectile diameter of 0 mm or `decimal.max_tenths` 110
- **THEN** each built-in target loads with a detection reference, and the core refuses each custom target with the error of its field, for example "black.diameter_mm must be a positive number"

#### Scenario: Linear decimal model needs a uniform ring step
- **WHEN** a custom target has `decimal.model` `linear` and ring radii of 5, 15 and 30 mm
- **THEN** the core refuses the target with an error that names `per_band`, and a ring step that is different by 0.04 mm only is accepted

#### Scenario: Station refuses an invalid custom target
- **WHEN** a client sends `POST /api/v1/targets` with a black diameter of −1 mm
- **THEN** the station answers 400 `invalid_args` with the list of problems, and the target list keeps its 5 entries

### Requirement: FR-SCO-002 Integer scoring with outward/inward gauging in integer µm
The core SHALL give the integer score `max{ n : d_um ≤ S_n }`, or 0 outside the outermost ring, from the shot distance and the ring radii in integer micrometres, with `S_n = R_n + r_p` for outward gauging and `S_n = R_n − r_p` for inward gauging. A ring with a negative `S_n` SHALL give no score.

Priority: M (Must) · Milestone: M1 · Ref: 07 §4.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core scores the vectors of `data/scoring-test-vectors.json` on the 10 m air rifle target with a 4.5 mm pellet
- **THEN** a shot at 2.5 mm scores 10, at 2.501 mm 9, at 25.0 mm 1 and at 25.001 mm 0 (miss)

#### Scenario: Integer micrometres avoid float errors
- **WHEN** a 10 m air rifle shot is 19.75 mm from the centre
- **THEN** the core gives the integer score 3 and the decimal score 3.1, not 3.0

#### Scenario: Score does not increase with distance
- **WHEN** the property test scores two random distances on each built-in target in the same direction
- **THEN** the shot nearer to the centre never has a lower integer or decimal score

#### Scenario: Inward gauging
- **WHEN** a custom target with the ring radii 5, 15 and 30 mm and inward gauging gets shots with a 4.5 mm projectile (`crates/oosst-core/src/targets.rs`)
- **THEN** a shot at 2.75 mm scores 10, at 2.751 mm 9, at 12.75 mm 9, at 27.75 mm 8 and at 27.751 mm 0 (miss)

#### Scenario: Inward gauging with a ring smaller than the projectile
- **WHEN** a custom target with the ring radii 1, 6 and 11 mm and inward gauging gets shots with a 4.5 mm projectile, with each decimal model (`crates/oosst-core/src/targets.rs`)
- **THEN** no shot scores the ring 10: a shot at 0 mm scores 9 (9.7), at 3.75 mm 9, at 8.75 mm 8 and at 8.751 mm 0 (miss), and the live distance graph has no reference line for the ring 10

### Requirement: FR-SCO-003 Decimal scoring (linear and per-band models), truncated and capped
The core SHALL give the decimal score in integer tenths with the `linear`, `per_band` or `equal_tenths_of_10band` model of docs/07 §4.2–4.3, truncated (never rounded), limited to the ring of the integer score, capped at `decimal.max_tenths`, and 0 for a miss. The core SHALL refuse coordinates that are not finite.

Priority: M (Must) · Milestone: M1 · Ref: 07 §4.2–4.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core scores the vectors of `data/scoring-test-vectors.json` (`linear` model)
- **THEN** each result is equal to the vector, for example 10 m air rifle 0.25 mm gives 109, 0.26 mm 108, 8.0 mm 78; 10 m air pistol 50.0 mm gives 47; 25 m rapid fire 64.8 mm gives 97; 25 m precision 100.0 mm gives 71

#### Scenario: Per-band model for rings that are not uniform
- **WHEN** a custom target has the thresholds S10 = 7.25 mm, S9 = 17.25 mm and S8 = 32.25 mm
- **THEN** the core gives 107 at 0 mm, 100 at 7.25 mm, 99 at 7.251 mm, 95 at 12.25 mm, 88 at 20.0 mm, 80 at 32.25 mm and 0 at 32.251 mm

#### Scenario: Equal tenths of the top band
- **WHEN** the 25 m precision target uses `equal_tenths_of_10band` with a 5.6 mm projectile
- **THEN** the core gives 109 at 0 mm, 105 at 13.9 mm, 100 at 27.8 mm, and the linear values 99 at 27.801 mm and 90 at 52.8 mm

#### Scenario: Decimal score in the ring of the integer score
- **WHEN** a custom target has the rings 5, 4 and 3 with the diameters 20, 30 and 40 mm and `max_tenths` 109, and the core scores a shot at 0 mm with a 4.5 mm projectile
- **THEN** each decimal model gives 59 tenths for the integer score 5
- **AND** the decimal score divided by 10 is the integer score at each distance, also for the ring scores 10, 8 and 6, and for ring steps of 8.00 mm and 8.05 mm

#### Scenario: Coordinates that are not finite
- **WHEN** the core scores a shot with the x coordinate NaN
- **THEN** the core returns an error and no score

### Requirement: FR-SCO-004 Inner-ten rules touch, shot_out and decimal_threshold
The core SHALL set the inner-ten flag only for an integer score of 10, with the rule of the target: `touch` (d ≤ R_inner + r_p), `shot_out` (d ≤ r_p − R_dot) or `decimal_threshold` (tenths ≥ `threshold_tenths`).

Priority: M (Must) · Milestone: M1 · Ref: 07 §4.4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core scores the inner-ten vectors with the default projectiles
- **THEN** the 10 m air pistol (`touch`, Ø 5.0) gives X at 4.75 mm and no X at 4.751 mm, the 10 m air rifle (`shot_out`, dot Ø 0.5) gives X at 2.0 mm and no X at 2.01 mm, and the 25 m precision target gives X at 15.3 mm and no X at 15.301 mm

#### Scenario: Inner ten implies ten
- **WHEN** the property test scores random distances on each built-in target
- **THEN** each shot with the inner-ten flag has the integer score 10, and the decimal score divided by 10 is the integer score

#### Scenario: Rule needs its parameter
- **WHEN** a custom target has the rule `touch` with `reference_diameter_mm` 0, or the rule `decimal_threshold` without `threshold_tenths`
- **THEN** the core refuses the target with an `inner_ten` error

#### Scenario: Decimal threshold
- **WHEN** a custom target with S10 = 7.25 mm has the rule `decimal_threshold` with 105 tenths, and then with 90 tenths (`crates/oosst-core/src/targets.rs`)
- **THEN** with 105, a shot at 2.25 mm (10.5) is an inner ten and a shot at 2.251 mm (10.4) is not; with 90, a shot at 7.25 mm (10.0) is an inner ten and a shot at 7.251 mm (9.9) is not

### Requirement: FR-SCO-005 Integer and tenths totals per scope
The core SHALL sum the counted values (`counted_int`, `counted_tenths`) of the shots into integer totals and integer-tenths totals per shot kind, per series, per phase and for the session.

Priority: M (Must) · Milestone: M1 · Ref: 07 §4.5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a 10 m air rifle qualification has the sighter 10.4 and the match shots 10.9, 10.1 and 9.8
- **THEN** the match totals are 308 tenths and 29 points with 1 inner ten, the sighter total is 104 tenths, and the phase totals of the match phase count 3 match shots

#### Scenario: Series totals
- **WHEN** a 10 m air pistol qualification has 60 match shots that each score 9 (9.5)
- **THEN** the core makes 6 series rows of 10 shots with 90 points each, and the match total is 540 points and 5700 tenths

#### Scenario: Totals in the live view
- **WHEN** a free-training session has 10 simulated shots (E2E-01)
- **THEN** the practice totals in the snapshot are the sums of the valid shot scores, and the summary shows the same total in tenths

#### Scenario: Start of the match after the sighters
- **WHEN** a session has 28 sighters and the match phase starts (`web/src/SessionRuntime.test.ts`)
- **THEN** the session bar shows 0 shots and the total 0.0 until the first match shot, and not the total of the sighters

#### Scenario: Result of a session in History
- **WHEN** a session has 3 sighters and 12 match shots, and 1 match shot counts as 0 because it is out of its window
- **THEN** the session list, the progress values and the report have 12 shots and the total of the 11 other match shots, in the series of the session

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

#### Scenario: Recompute of a session with a target swap
- **WHEN** a session has shots on the precision target and, after a target swap, on the rapid-fire target, and a history job derives it again
- **THEN** each shot has the score of the target that it was shot on

#### Scenario: Unknown target of a stored shot
- **WHEN** a history job derives a shot whose target the station does not know
- **THEN** the shot keeps its stored score and metrics

#### Scenario: An automatic recompute is not a change of the user
- **WHEN** the station starts with an ended session that has another `computed_with` and metrics with the control time 700 ms, or imports such a session (`crates/oosst-station/src/history/tests_import.rs`)
- **THEN** the metrics keep the control time 700 ms, and after the start `updated_utc` stays the same, so the range hub sees no change; a recompute that the user starts sets `updated_utc`

### Requirement: FR-SCO-010 Both integer and decimal values stored for every shot
The station SHALL store the integer and the decimal score (tenths) of every shot. Each browser SHALL select its score display, decimal or integer (`oosst.v1.view.live.score_mode`), with a switch in Live, Coach, History, the hub and Settings. The scores, totals, averages and bests SHALL follow it. In the integer mode the core SHALL compute them from whole points.

Priority: M (Must) · Milestone: M1 · Ref: 07 §1, 13 §1.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the live view shows a series with the shots 10.4 and 10.6 and the user presses D
- **THEN** the last-shot card changes from "10.6" to "10" and the series total from "21.0" to "20"

#### Scenario: Both values in storage
- **WHEN** the station stores a shot
- **THEN** the `shot` table row has `score_int` and `score_tenths`, and both columns are NOT NULL

#### Scenario: Whole points in the statistics
- **WHEN** a session has a first series with 10.9 and 9.9 and a second series with 10.0 and 10.1, and the user selects "Integer"
- **THEN** the series show 19 and 20, the best series changes from the first to the second one, and the average is 9.75

#### Scenario: Integer bests
- **WHEN** session A has the total 195.9 (188 points), session B has the total 195.0 (190 points), and the user selects "Integer" in History → Progress
- **THEN** the best total changes from 195.9 of session A to 190 of session B

#### Scenario: One switch for all views
- **WHEN** the user selects "Integer" in the Live view and then opens History
- **THEN** the switch of History shows "Integer", and the session list, the statistics and the shot table show whole points

### Requirement: FR-SCO-008 Custom target editor with validation and live preview
The system SHALL let the user make, change, delete, import and export custom targets in an editor that validates each change with the core and shows a live preview. Built-in targets SHALL stay read-only; the user copies a built-in target to change it.

Priority: S (Should) · Milestone: M8 · Ref: 13 §7.4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Copy a built-in target
- **WHEN** the user selects Copy on the 10 m Air Pistol row, enters the name "Club pistol" and saves
- **THEN** the list has a custom row "Club pistol", and the New session dialog offers it as a target

#### Scenario: Validation and preview
- **WHEN** the user enters a black diameter of 0 mm in the editor
- **THEN** the editor shows the core message, Save is disabled, and the preview draws the last valid document

#### Scenario: Edit a custom target
- **WHEN** the user changes a ring diameter of a custom target and saves
- **THEN** the station stores the document with the next version, and the preview of the row shows the new ring

#### Scenario: Two changes at the same time
- **WHEN** two devices change different fields of one custom target or one custom preset at the same time (`crates/oosst-station/src/presets_api_tests.rs`)
- **THEN** the station stores both changes

#### Scenario: Delete, import and export
- **WHEN** the user exports a custom target, deletes it after the confirmation, and imports the exported file
- **THEN** the export is the document as `<id>.json`, the delete removes the row, and the import adds a custom row with a new id

#### Scenario: Station refusal
- **WHEN** the station refuses a save (for example, the open session uses the target)
- **THEN** the editor shows the station message and keeps the edits

#### Scenario: Another editor during a slow save
- **WHEN** the user saves a target, presses Cancel before the answer of the station, and opens the editor of another target (`web/src/librarySaves.test.tsx`)
- **THEN** the late answer does not close the second editor, and the text in it stays; while a save runs, the fields of its editor take no change

#### Scenario: Delete after the session
- **WHEN** the user ends a session on a custom target, deletes the target and starts a session on another target
- **THEN** the station deletes the target and starts the session, and the stored session keeps its copy of the target

#### Scenario: Type a decimal value
- **WHEN** the user types a ring diameter of 0.50 mm key by key (`fr_sco_008_takes_a_decimal_typed_key_by_key`)
- **THEN** the field shows `0.50` and the target has a ring diameter of 0.5 mm

#### Scenario: Size limit
- **WHEN** a target definition has a ring, a black, a reference, a projectile or a card with a size of more than 10 000 mm (`crates/oosst-core/src/targets.rs`)
- **THEN** the station refuses the definition and names the size, because the scoring calculates with integer micrometres
