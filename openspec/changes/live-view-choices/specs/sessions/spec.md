## MODIFIED Requirements

### Requirement: FR-SES-001 Sessions never start automatically
The station SHALL create a session only when a client confirms the New session dialog (`POST /api/v1/session`) with a preset and overrides. A preset with `start: auto` SHALL start the session at that creation; any other preset SHALL wait in CREATED for Start.

Priority: M (Must) · Milestone: M5 · Ref: 12 §1, 13 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client creates a session with the default preset, and another client creates a session with the preset `issf_10m_ap_qualification`
- **THEN** the default preset is `free_training` and its session is `running` at once, and the qualification session is `created` with Start and Cancel available

#### Scenario: New session takes all overrides
- **WHEN** the user starts a session with a shooter, an equipment profile, a discipline and a projectile override
- **THEN** the session row stores each value and the session actor uses them, and the New session dialog has no fire mode field

#### Scenario: Session never starts automatically
- **WHEN** the station starts or a device reconnects
- **THEN** no session is created until the user confirms the New session dialog

#### Scenario: Refused setup creates no session
- **WHEN** a client sends `POST /api/v1/session` with an unknown shooter, an archived shooter, an unknown equipment id, an unknown discipline id or the removed field `fire_mode`
- **THEN** the station answers 400 or 422 with the reason (for `fire_mode`: 400 `invalid_args` with `details.field` `fire_mode` and a message that the station labels each shot), and `GET /api/v1/session` still has the status `idle`

#### Scenario: Default session preset
- **WHEN** the user sets "Default session preset" to a custom preset and opens the New session dialog
- **THEN** the dialog has this preset selected, and `POST /api/v1/session` without `preset` uses it too

#### Scenario: State message while the dialog is open
- **WHEN** the user selects a target in the New session dialog and a state message of the ended session comes (`web/e2e/live.spec.ts`)
- **THEN** the dialog keeps the selected target

### Requirement: FR-SES-005 Shot kinds, statuses and the out-of-window flag
The engine SHALL give each shot a kind (match, sighter, practice, calibration) and a status (valid, deleted, excluded, unscored). A shot outside a series window SHALL get the `out_of_window` flag and the policy of its phase (`flag`, `zero` or `reject`). In free training the sighter toggle SHALL mark the next shots as sighters.

Priority: M (Must) · Milestone: M4 · Ref: 12 §1, §3.1, §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a 25 m precision stage gets a shot at 190 s before the series window opens, with the policy `flag`, `zero` or `reject`
- **THEN** with `flag` the shot has `out_of_window` and a sixth shot in the five-shot window has `out_of_window` and counts 9, with `zero` the shot has `out_of_window`, status valid, the counted values 0 and the real score 7, and with `reject` the engine creates no shot and counts one `out_of_window` rejection

#### Scenario: Sighter toggle in free training
- **WHEN** the user switches the sighter toggle on before a shot and off before the next shot in free training
- **THEN** the first shot is sighter number 1 and the second is practice number 2, and in a match preset the toggle is refused

#### Scenario: Excluded status is produced
- **WHEN** the user excludes a shot from statistics
- **THEN** the shot gets status excluded, it does not count in totals or statistics, it stays visible in the shot table, the user can include it again, and each change writes an audit entry

#### Scenario: Out-of-window policies
- **WHEN** a shot comes outside a series window
- **THEN** `flag` keeps the score, `zero` counts 0 and keeps the real score, and `reject` creates no shot

#### Scenario: Metrics after an exclusion in History
- **WHEN** the user excludes a shot of a saved session, includes it again or changes its kind
- **THEN** the stored metrics of all shots are equal to the metrics of a recompute of the changed session with the same control time

#### Scenario: Metrics after an exclusion in Live
- **WHEN** the user excludes a shot of the live session (`web/e2e/live.spec.ts`)
- **THEN** the shot table shows the new metric values of the other shots without a new shot
