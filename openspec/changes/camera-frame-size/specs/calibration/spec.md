## MODIFIED Requirements

### Requirement: FR-CAL-004 Scale modes locked/auto/manual
The scale modes `locked` and `manual` SHALL use `s_locked`. The mode `auto` SHALL use the running estimate, or refuse a transform without one. The scale-lock step SHALL set s_locked = median(r) / R_ref (R_ref: half the black diameter) from the first window of ≥ 100 valid detections over ≥ 1 s, and SHALL report the radius spread. A locked scale SHALL be valid for the image size of its lock only. "Lock scale" SHALL refuse a disc below the tracking gate.

Priority: M (Must) · Milestone: M6 · Ref: 10 §4.2, §6.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core builds the aim transform of a 640×480 frame (`crates/oosst-core/src/geometry/params.rs`)
- **THEN** `auto` without an estimate is refused with `InvalidScale`, `auto` with the estimate 1.5 px/mm uses 1.5 px/mm, and `locked` at 2.0 px/mm uses 2.0 px/mm and ignores the estimate 1.5 px/mm

#### Scenario: Scale lock collects enough samples
- **WHEN** the user runs the scale-lock step
- **THEN** the station collects at least 100 valid detections over at least 1 s and sets s_locked = median(r) / R_ref

#### Scenario: Unstable detection warning
- **WHEN** the IQR of r divided by the median is above 2 %
- **THEN** the report shows the spread and warns about unstable detection with advice on lighting or focus

#### Scenario: Window limits
- **WHEN** the step gets detections with r = 50 px at 500 fps, and then at 10 fps (`crates/oosst-core/src/wizard/tests.rs`)
- **THEN** at 500 fps the result comes with the 501st detection after 1 000 000 µs, at 10 fps it comes with the 100th detection, a detection without a radius is not valid, s_locked is 50 / 29.75 px/mm, and accept stores mode `locked` with `r_ref_mm` 29.75

#### Scenario: Spread limit
- **WHEN** the radii spread evenly by ±1.5 %, and then by ±3 %
- **THEN** the first spread is below 2 % and stable without a warning, the second spread is between 2 % and 4 % with a warning that contains "lighting" and "focus", and the warning does not block the result

#### Scenario: Station scale lock and radius gate
- **WHEN** the station runs the scale-lock step on a simulated camera at 2.0 px/mm and the user accepts (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** s_locked is 2.0 ± 0.02 px/mm with a measured IQR above 0, a `wizard` version stores mode `locked`, and the tracker radius gate becomes s_locked × 29.75 px

#### Scenario: Manual scale
- **WHEN** the core builds the aim transform with the mode `manual` and the entered scale 3.25 px/mm (`crates/oosst-core/src/geometry/params.rs`)
- **THEN** the transform uses 3.25 px/mm with and without the estimate 1.5 px/mm, and `manual` without an entered scale is refused with `InvalidScale`

#### Scenario: Saved camera that is not connected
- **WHEN** the saved camera has a scale lock for the target and is not connected (`web/e2e/calibrationProfiles.spec.ts`)
- **THEN** the Calibration page shows the stored scale in px/mm, and it shows no scale state when no camera is saved

#### Scenario: Lock scale without a certain disc
- **WHEN** "Lock scale" on the Camera page finds only a spot with the radius 5.89 px and the confidence 0.00, and `gate.min_confidence` is 0.5 (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** the station refuses the lock with the confidence, the limit and the advice about the aim, the focus and the light, and the stored scale does not change

#### Scenario: Scale lock while the camera reads its modes
- **WHEN** the user locks the scale before the camera gives its modes (`web/src/lateAnswers.test.tsx`)
- **THEN** the page keeps the new scale after the modes arrive

#### Scenario: Target check with a slow camera
- **WHEN** automatic exposure lowers the camera to 5 fps, and the user finds the target or locks the scale 220 ms after the newest frame (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** the station uses the newest frame, and it says "Camera processing is falling behind" only when this frame is older than 100 ms and older than two periods of the delivered rate, or older than 1 s

#### Scenario: Another image size
- **WHEN** the scale was locked at 96×96 px and the camera gives frames of 64×48 px (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the frames have no aim point, the station has no scale for the target, it refuses a new camera session, and the wizard measures the scale again

#### Scenario: Two equipment profiles with different image sizes
- **WHEN** profile A has a scale of 640×480 px and profile B has a scale of 1280×720 px of the same camera and target, and the user selects A again (`crates/oosst-station/src/camera/aim.rs`)
- **THEN** the station uses the scale of A with 640×480 px, and the aim continues without a new scale lock

#### Scenario: Lock scale keeps the zero
- **WHEN** the target has the zero (3.2, −1.0) mm and the user presses "Lock scale"
- **THEN** the answer and the fields show the zero (3.2, −1.0) mm

### Requirement: FR-CAL-007 A calibration wizard chaining all steps, each also runnable individually
The core wizard SHALL run device check, orientation, image quality, scale lock, roll, A/V tap test, MPI zero and teach shots in that order, with accept, retry and skip. Each step SHALL also run alone. The station SHALL run the wizard in a calibration phase of a camera session, and SHALL create a `quick_zero_then_free` session when no session runs.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core wizard chains the steps, the device check, the orientation and the image quality pass, and the user skips the other steps (`crates/oosst-core/src/wizard/tests.rs`)
- **THEN** accept without a result is refused with `NoResult`, the steps come in the order above, the first three statuses are passed and the others are skipped, an upright camera changes nothing, a skip after the end is refused with `Finished`, and each step alone has one step

#### Scenario: Wizard chains the steps
- **WHEN** the user starts the calibration wizard
- **THEN** the wizard runs device check, orientation, image quality, scale lock, roll, tap test, zeroing and teach shots in that order, and each step can also run alone

#### Scenario: Start without a session
- **WHEN** a client starts the wizard and no session runs (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** a running camera session with preset `quick_zero_then_free` starts in a calibration phase with 8 steps, a second start gets 409, and stop returns the session to the free phase

#### Scenario: Start during a session
- **WHEN** a client starts the orientation step during a free-training camera session
- **THEN** the same session enters a calibration phase with shot kind `calibration`, stop returns it to the free phase, and a match preset refuses the phase with `CalibrationNotAllowed` (`crates/oosst-core/src/session/tests_engine.rs`)

#### Scenario: Simulator mode with the default library
- **WHEN** the wizard runs in simulator mode with the default library (`crates/oosst-station/tests/calibration_wizard.rs`, `web/e2e/wizard.spec.ts`)
- **THEN** the wizard shows the result, stores no version, and states that the result is not stored

#### Scenario: Device and mode check
- **WHEN** the camera delivers 95 % or more of the requested rate, and the brightness change of the light is below `ui.footer.flicker_warn_pct` (`crates/oosst-core/src/wizard/tests.rs`)
- **THEN** accept passes the step; a lower rate or flickering light refuses accept, a missing measurement gives `NoResult`, and automatic exposure gives only advice

#### Scenario: Teach step
- **WHEN** the step `teach_shots` is active and the equipment profile has no taught shot
- **THEN** accept is refused with `NoResult`, and one taught fire kind (live or dry) passes the step without a parameter change

#### Scenario: Summary at the end
- **WHEN** the user accepts a mirrored orientation and the wizard ends (`web/e2e/wizard.spec.ts`)
- **THEN** the summary shows `orientation.mirror_h` with the value before and after, and a wizard without a change shows "No change"

#### Scenario: Another change while the wizard runs
- **WHEN** a client nudges the zero up by 0.5 mm while the orientation step runs alone, and the user then accepts the step (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** the new version has the accepted orientation and the nudged zero

#### Scenario: Zero change before the zeroing step ends
- **WHEN** a client changes the zero while the zeroing step is active or comes later in the wizard
- **THEN** the station refuses the change with 409, and the message tells the user to finish or stop the wizard

#### Scenario: Accept button of a refused result
- **WHEN** the orientation step has a result without a proposal, the vertical check of the roll failed, or the tap test is above the MAD limit (`web/src/wizardAccept.test.ts`)
- **THEN** "Accept" is not active; it is active for a proposal, a correct vertical check and an accepted tap test

#### Scenario: New station
- **WHEN** the camera has no scale for the target, and the user starts the wizard with all steps (`crates/oosst-station/tests/calibration_wizard.rs`, `web/e2e/wizard.spec.ts`)
- **THEN** the wizard starts a camera session, the steps up to the scale lock measure from the raw pixels, "Skip step" is not active at the scale lock, and after its accept the camera has a calibration and the session has aim points

#### Scenario: Ready after the scale lock
- **WHEN** the user of a new station accepts the scale lock in the wizard with all steps (`web/e2e/wizard.spec.ts`, `web/src/wizardAccept.test.ts`)
- **THEN** the wizard says that the station is ready to measure shots and that the next steps are optional, "Stop wizard" becomes "Close wizard", and "Open the Live view" closes the wizard and shows the Live view

#### Scenario: New station and one step alone
- **WHEN** the camera has no scale for the target, and a client starts one of the steps roll, tap test, zeroing or teach shots alone (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** the station answers 409 with the text "The camera has no scale for this target. Run the step Scale lock first.", and it creates no session

#### Scenario: Stop before the first scale lock
- **WHEN** the user stops the wizard and the camera still has no scale for the target (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** the station ends and discards the session of the wizard, because it would have no aim points

#### Scenario: The wizard comes first on the page
- **WHEN** the owner opens Settings → Calibration on a station without a scale and starts the wizard (`web/e2e/wizard.spec.ts`)
- **THEN** the wizard is above the manual values with the target that it calibrates, the running wizard shows the only camera preview of the page, and the manual scale lock is hidden until the wizard ends

#### Scenario: From the wizard to the Live view
- **WHEN** the wizard ends and the user selects "Open the Live view" (`web/e2e/wizard.spec.ts`)
- **THEN** the wizard closes and the Live view shows

#### Scenario: Preview next to the steps
- **WHEN** the wizard ends or the user goes to another page (`web/src/WizardPreview.test.tsx`)
- **THEN** the page closes the preview stream, and the next requests of the page do not wait for it

#### Scenario: Preview without a picture
- **WHEN** the station refuses the preview while the wizard runs (`web/src/WizardPreview.test.tsx`)
- **THEN** the wizard shows the reason of the station and "Try again", which opens the preview again

#### Scenario: Next phase during the wizard
- **WHEN** a client sends `session.phase.next` while the wizard runs (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** the session continues in the free phase and the wizard ends

### Requirement: FR-CAL-010 MPI zeroing with N calibration shots (excluded from results)
The MPI zero step SHALL collect `calibration.mpi_shots` calibration shots (default 5, range 3 to 20) and SHALL set Z_new = Z_old + (P_aim − MPI). Accept SHALL store a version with reason `mpi`. A zero change above the ring-8 radius SHALL give a warning. Calibration shots SHALL have kind `calibration` and SHALL not count in totals, series, statistics or metrics.

Priority: M (Must) · Milestone: M6 · Ref: 10 §6.6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core step with 3 shots and the zero (0.5, −0.5) mm gets shots at (1, 1), (3, 1) and (2, 4) mm (`crates/oosst-core/src/wizard/tests_tap.rs`)
- **THEN** the MPI is (2, 2) mm, the change is (−2, −2) mm, the new zero is (−1.5, −2.5) mm, and a fourth shot is not taken

#### Scenario: MPI zero from calibration shots
- **WHEN** the user fires 3 calibration shots at (1,1), (3,1) and (2,4) mm while aiming at the centre
- **THEN** the zero changes by (-2, -2) mm (AT-CAL-06), a calibration version with reason mpi is stored and the shots have kind calibration

#### Scenario: Calibration shots are excluded
- **WHEN** a session contains calibration shots
- **THEN** the shots do not count in totals, series, statistics or metrics

#### Scenario: Large zero change
- **WHEN** the step asks for 1 shot and gets 3 shots at (30, 0) mm on the 10 m air pistol target
- **THEN** the step uses at least 3 shots, and the result is `large` with a warning, because the change is above the ring-8 radius of 24.0 mm

#### Scenario: Station MPI zero
- **WHEN** the station runs the zeroing step on the simulated shots of `cal_shots.json` (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** the shot positions and the change (−2, −2) mm are within 0.1 mm, the `mpi` version zero is the old zero plus the change, the session summary has no series, and the History analysis has 0 shots

#### Scenario: Zero entry during the wizard
- **WHEN** the zeroing step of the wizard is active or comes later, and a client enters a zero in Settings (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** the station refuses the entry with 409, because the result of the step would replace it

### Requirement: FR-CAL-016 Warnings for calibration age, target change and scale lock
The readiness check SHALL warn when the current calibration version is older than `ui.footer.calibration_age_warn_days` (default 14), when the equipment is calibrated for another target but not for this one, when no version exists, when the camera has no scale for the target at its image size, when the black of the target changed after the scale lock, or when the scale is not locked.

Priority: S (Should) · Milestone: M6 · Ref: 13 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core checks a version of 15 days with the scale mode `auto` and a limit of 14 days (`crates/oosst-core/src/readiness.rs`)
- **THEN** the warnings are `old` with `age_days` 15 and `scale_not_locked`, and a locked or manual version of 14 days with a scale has no warning

#### Scenario: Target changed
- **WHEN** the camera has a locked calibration for the air pistol target and the station answers the readiness check for the air rifle target (`crates/oosst-station/tests/readiness.rs`)
- **THEN** the calibration item is `fail` with the warning `target_changed`, and for the air pistol target it is `ok` with `age_days` 0

#### Scenario: Warning text
- **WHEN** the Live view shows an old calibration of 30 days with the limit 14 (`web/e2e/readiness.spec.ts`)
- **THEN** the item is `warn` and says "The calibration is 30 days old (more than 14). Check it with the calibration wizard."

#### Scenario: No scale for the image size, or another target size
- **WHEN** the camera has no scale for the target at its image size, or the black diameter of the target changes from 59.5 mm to 30 mm after the scale lock (`crates/oosst-core/src/readiness.rs`)
- **THEN** the calibration item is `fail` with `scale_missing` or `target_size`, and the New session dialog shows it before the user creates the session
