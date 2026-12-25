## MODIFIED Requirements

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
