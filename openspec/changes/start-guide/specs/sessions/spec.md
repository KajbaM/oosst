## MODIFIED Requirements

### Requirement: FR-SES-001 Sessions never start automatically
The station SHALL create a session only when a client confirms the New session dialog (`POST /api/v1/session`) with a preset and overrides, or selects "Try a demo" (FR-UI-010). A preset with `start: auto` SHALL start the session at that creation; any other preset SHALL wait in CREATED for Start.

Priority: M (Must) · Milestone: M5 · Ref: 12 §1, 13 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client creates a session with the default preset, and another client creates a session with the preset `issf_10m_ap_qualification`
- **THEN** the default preset is `free_training` and its session is `running` at once, and the qualification session is `created` with Start and Cancel available

#### Scenario: New session takes all overrides
- **WHEN** the user starts a session with a shooter, an equipment profile, a discipline and a projectile override
- **THEN** the session row stores each value and the session actor uses them, and the New session dialog has no fire mode field

#### Scenario: Session never starts automatically
- **WHEN** the station starts or a device reconnects
- **THEN** no session is created until the user confirms the New session dialog or selects "Try a demo"

#### Scenario: Refused setup creates no session
- **WHEN** a client sends `POST /api/v1/session` with an unknown shooter, an archived shooter, an unknown equipment id, an unknown discipline id or the removed field `fire_mode`
- **THEN** the station answers 400 or 422 with the reason (for `fire_mode`: 400 `invalid_args` with `details.field` `fire_mode` and a message that the station labels each shot), and `GET /api/v1/session` still has the status `idle`

#### Scenario: Default session preset
- **WHEN** the user sets "Default session preset" to a custom preset and opens the New session dialog
- **THEN** the dialog has this preset selected, and `POST /api/v1/session` without `preset` uses it too

#### Scenario: State message while the dialog is open
- **WHEN** the user selects a target in the New session dialog and a state message of the ended session comes (`web/e2e/live.spec.ts`)
- **THEN** the dialog keeps the selected target

#### Scenario: The camera is the first choice
- **WHEN** the user opens the New session dialog, also after a session with the simulator (`web/e2e/live.spec.ts`)
- **THEN** the input source is "Camera", and "Simulator" is the second choice

#### Scenario: The optional fields are closed
- **WHEN** the user opens the New session dialog in a new browser at 1366×768 (`web/e2e/responsive.spec.ts`)
- **THEN** the input source, the target, the mode, the session name and "Create session" are in view without a scroll, and "More details" has the shooter, the equipment profile, the discipline, the notes, the tags and the conditions

#### Scenario: The dialog names what a camera session needs
- **WHEN** the input source is "Camera", no camera is selected and the target has no calibration (`web/e2e/live.spec.ts`, `web/src/SessionInputSource.test.ts`)
- **THEN** the dialog shows one line for each of the two items before the user creates the session, "Select camera" opens the Camera settings, "Calibrate" opens the Calibration settings, and the simulator shows no such line
