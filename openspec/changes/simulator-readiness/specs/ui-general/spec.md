## MODIFIED Requirements

### Requirement: FR-UI-010 Start guide for a new station
Before the first session since the station start, the Live view SHALL show a start guide while the camera, the microphone or the calibration is `fail`, or while the devices are simulated. It SHALL start a simulator demo with one click. With an open setup step, it SHALL show each step and one button for the next step. The user SHALL be able to hide it. A client that cannot create a session or run the wizard SHALL not see it.

Priority: S (Should) · Milestone: M9 · Ref: 13 §3.1

#### Scenario: Demo with one click
- **WHEN** the user of a station without a calibration selects "Try a demo" (`web/e2e/wizard.spec.ts`)
- **THEN** a session with the simulator and the preset `free_training` runs at once, the guide closes, and a notice tells what the trace, the shots and the replay show

#### Scenario: Demo on a phone
- **WHEN** the user selects "Try a demo" in a window of 390×844 px (`web/e2e/wizard.spec.ts`)
- **THEN** the page moves so that the demo notice and the full target are on the screen

#### Scenario: Demo on a laptop
- **WHEN** the demo runs in a window of 1366×768 px and has a shot (`web/e2e/wizard.spec.ts`)
- **THEN** the demo notice and the first row of the shot table are fully on the screen

#### Scenario: From the demo to the camera
- **WHEN** the user selects "End the demo and set up my camera"
- **THEN** the demo session is `ended`, and Settings → Camera shows

#### Scenario: Next step of the setup
- **WHEN** the camera and the microphone are ready and the calibration is missing
- **THEN** the guide shows two steps as done and the calibration as open, and its one setup button "Calibrate" opens Settings → Calibration

#### Scenario: Hidden guide
- **WHEN** the user selects "Hide this guide" and loads the page again
- **THEN** the guide does not show, and the readiness line of FR-PRO-003 shows

#### Scenario: Complete setup
- **WHEN** the camera, the microphone and the calibration of a real camera are `ok` or `warn`
- **THEN** the Live view shows no guide

#### Scenario: Station with simulated devices
- **WHEN** a station starts with `--simulate` and a scenario with a calibration (`web/e2e/wizard.spec.ts`)
- **THEN** the guide shows "Try a demo" and no setup steps, and the calibration item of the readiness tells that the simulated camera needs no calibration
