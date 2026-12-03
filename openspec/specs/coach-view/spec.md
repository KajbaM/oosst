# Coach View Specification

## Purpose
The Coach view: the panel grid, the camera preview, the composite, notes and tags, the sound event log, the shot drawer and the calibration panel. Narrative: `docs/design/13-ui-ux-specification.md` §5.2.

## Requirements

### Requirement: FR-COACH-003 Composite with scopes and overlays (MPI, enclosing circle, ES, R50)
The Composite view SHALL show the shots of a selected scope (a series, the session or a custom selection) with the MPI, the enclosing circle, the extreme spread and the R50 as overlays, computed by the core.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user opens the Composite tab, selects the scope "Session" and turns on the MPI, enclosing circle, extreme spread and R50 overlays
- **THEN** the target shows every valid shot of the session with the four overlays from the core group values, and the G key shows the same overlays on the live target

#### Scenario: Centre on MPI
- **WHEN** the composite shows shots at (0, 0) and (4, 0) and the user checks "Centre on MPI" (`web/e2e/ui.spec.ts`)
- **THEN** the drawing has the MPI at the target centre, the shown MPI x is 0, the MPI value stays 2.0 and the enclosing circle stays 4.0, and the choice is kept for this browser

### Requirement: FR-COACH-001 Configurable panel grid with Tablet and Wide presets, saved per client
The system SHALL satisfy this requirement: Configurable panel grid with Tablet and Wide presets, saved per client.

Priority: M (Must) · Milestone: M7 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Layout presets
- **WHEN** the user selects the layout preset "Tablet" or "Wide" in the Coach view
- **THEN** the grid shows the panel set and the positions of that preset

#### Scenario: Layout is saved per client
- **WHEN** the user hides, shows or moves a panel and reloads the page
- **THEN** the same layout comes back from `oosst.v1.view.coach.layout`, and a second client keeps its own layout

#### Scenario: Panels share one implementation
- **WHEN** the Coach view shows the live target, the composite or the shot table
- **THEN** the panel uses the same component as the Live or History view, with the same values

### Requirement: FR-COACH-002 Camera preview with vector overlays and debug modes, streamed only…
The system SHALL satisfy this requirement: Camera preview with vector overlays and debug modes, streamed only while visible.

Priority: M (Must) · Milestone: M7 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Preview with overlay
- **WHEN** the camera preview panel is visible during a camera session
- **THEN** it shows the preview image with the detected circle, the calibrated centre crosshair, the fps and the confidence, in the debug mode raw, mask, edges or roi

#### Scenario: No stream while hidden
- **WHEN** the user hides the panel or leaves the Coach view
- **THEN** the client closes the preview stream and sets its debug mode to `raw`, and the station counts no preview frames for that client

### Requirement: FR-COACH-004 Live distance and speed graphs for the current episode
The system SHALL satisfy this requirement: Live distance and speed graphs for the current episode.

Priority: S (Should) · Milestone: M7 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Graphs with reference lines
- **WHEN** an aiming episode runs and the live graphs panel is visible
- **THEN** the panel scrolls the distance from centre and the speed against time, and shows the 10-ring and 9-ring distances as reference lines

#### Scenario: Shot marker
- **WHEN** a shot is created
- **THEN** the graphs mark the shot time and shade the control window

### Requirement: FR-COACH-005 Notes and quick tags on shots or times
The system SHALL satisfy this requirement: Notes and quick tags on shots or times.

Priority: M (Must) · Milestone: M7 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Quick tag on the selected shot
- **WHEN** the user selects shot 7 and presses the quick tag "flinch"
- **THEN** the station stores an annotation with the shot id, the text "flinch", the author role and the client name, and every client gets it on the `notes` channel

#### Scenario: Note at the current time
- **WHEN** no shot is selected and the user saves a free-text note
- **THEN** the annotation has the current session time `t_us` and no shot id

#### Scenario: Edit and delete
- **WHEN** the user edits or deletes an annotation
- **THEN** the station changes or removes the stored row, and every client gets the change on the `notes` channel

#### Scenario: Quick tags come from the settings schema
- **WHEN** the station has no changed value for `coach.quick_tags`
- **THEN** the panel shows "flinch", "good follow-through", "late", "breathing" and "trigger"

### Requirement: FR-COACH-006 Sound event log panel with promote and reject
The system SHALL satisfy this requirement: Sound event log panel with promote and reject.

Priority: M (Must) · Milestone: M7 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Log rows
- **WHEN** the sound event log panel is visible during a session
- **THEN** each row shows the decision, the reason, the level, the similarity and a mini waveform, newest first

#### Scenario: Promote from the panel
- **WHEN** the user presses Promote on a rejected row
- **THEN** the station runs `shot.promote`, and the row shows that it is promoted

#### Scenario: Reject from the panel
- **WHEN** the user presses Reject on an accepted row
- **THEN** the station soft-deletes the shot with an audit entry, and the row shows reason `manual_reject`

### Requirement: FR-COACH-007 Shot detail drawer
The system SHALL satisfy this requirement: Shot detail drawer.

Priority: M (Must) · Milestone: M7 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Open the drawer
- **WHEN** the user selects a row of the shot table in the Coach view
- **THEN** a drawer opens with a zoomed target and the shot trace, the timeline lanes, all metrics, the notes of the shot, Replay, and Delete or Restore

#### Scenario: Drawer follows the shot
- **WHEN** the drawer is open and the shot changes (rescore, delete, restore)
- **THEN** the drawer shows the new values without a reload

### Requirement: FR-COACH-008 Calibration panel, including last-shot click correction with scope
The system SHALL satisfy this requirement: Calibration panel, including last-shot click correction with scope.

Priority: M (Must) · Milestone: M7 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Last-shot correction with scope
- **WHEN** the user clicks the true position of the last shot on the panel target with the scope "current series"
- **THEN** the station runs the last-shot correction for that scope, and every client shows the moved shots

#### Scenario: MPI zero
- **WHEN** the user presses MPI zero with the last 5 shots and the scope "from now"
- **THEN** the station runs `calib.mpi_zero`, stores a calibration version, and moves later samples by the MPI offset

#### Scenario: Nudge
- **WHEN** the user presses a nudge arrow on the panel
- **THEN** the zero moves by `calibration.nudge_step_mm` with the selected scope, as on the Live nudge pad
