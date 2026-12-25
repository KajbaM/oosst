## MODIFIED Requirements

### Requirement: FR-UI-007 Responsive layouts
The UI SHALL have responsive layouts for a laptop (1366×768), for a tablet (Coach view in landscape and portrait, touch controls of 44 px or more, touch zoom) and for a phone viewer (390 px, one column).

Priority: M (Must) · Milestone: M7 · Ref: 13 §11 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Tablet coach layout
- **WHEN** the Coach view opens at 1024×768 or 1180×820, in landscape or portrait
- **THEN** all panels of the layout are usable without horizontal page scroll, and each touch control is at least 44 px

#### Scenario: Touch zoom
- **WHEN** the user pinches on the live target on a touch device
- **THEN** the target zooms and pans, and a double tap resets the zoom

#### Scenario: Phone viewer
- **WHEN** the UI opens at a phone width of 390 px
- **THEN** it shows the live target, the last shot and the shot table in one column, and the display controls of the target are below the target

#### Scenario: Laptop
- **WHEN** the Live view opens at 1366×768
- **THEN** the target, the control metrics, the graphs, the shot log and the session controls fit the viewport without page scroll

#### Scenario: Top bar with a running session
- **WHEN** a session runs and the user opens History at 1366×768 (`web/e2e/responsive.spec.ts`)
- **THEN** the top bar shows the session status and keeps the height that it has in the Live view, and at 768 px, 1024 px and 1180 px width it needs two rows at most

#### Scenario: Live view of the owner on each screen size
- **WHEN** the owner opens the Live view of a running session at 1366×768, 1180×820, 1024×768, 768×1024 and 390×844 (`web/e2e/responsive.spec.ts`)
- **THEN** the page has no horizontal scroll, each metric tile and each view tab shows its full text, and the series totals and the loop panel stay on the screen

#### Scenario: Time labels of the graphs
- **WHEN** the Live graphs show an aiming trace (`web/e2e/ui.spec.ts`)
- **THEN** no time label is cut at the bottom or at the right side of a graph

#### Scenario: Actions of a long dialog
- **WHEN** the user opens the New session dialog at 1366×768 or at 390×844 (`web/e2e/responsive.spec.ts`)
- **THEN** "Create session" is in view without a scroll, the actions do not cover the field that has the focus, and an error of the request is in view

### Requirement: FR-UI-010 Start guide for a new station
Before the first session since the station start, the Live view SHALL show a start guide while the camera, the microphone or the calibration is `fail`. The guide SHALL start a demo session with the simulator with one click. It SHALL show the state of each setup step, and one button for the next step. The user SHALL be able to hide it for this browser. A client that cannot create a session or run the wizard SHALL not see it.

Priority: S (Should) · Milestone: M9 · Ref: 13 §3.1

#### Scenario: Demo with one click
- **WHEN** the user of a station without a calibration selects "Try a demo" (`web/e2e/wizard.spec.ts`)
- **THEN** a session with the simulator and the preset `free_training` runs at once, the guide closes, and a notice tells what the trace, the shots and the replay show

#### Scenario: Demo on a phone
- **WHEN** the user selects "Try a demo" in a window of 390×844 px (`web/e2e/wizard.spec.ts`)
- **THEN** the page moves so that the demo notice and the full target are on the screen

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
- **WHEN** the camera, the microphone and the calibration are `ok` or `warn`
- **THEN** the Live view shows no guide
