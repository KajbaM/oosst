# Coach View Specification

## Purpose
The Coach view: the panel grid, the camera preview, the composite, notes and tags, the sound event log, the shot drawer and the calibration panel. Narrative: `docs/design/13-ui-ux-specification.md` §5.2.

## Requirements

### Requirement: FR-COACH-003 Composite with scopes and overlays (MPI, enclosing circle, ES, R50)
The Composite panel of the Coach view SHALL show the shots of a selected scope (a series, the session or a custom selection) with the MPI, the enclosing circle, the extreme spread and the R50 as overlays, computed by the core. The Live view SHALL NOT repeat the composite as a side tab.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user opens the Composite panel of the Coach view (Wide preset), selects the scope "Session" and turns on the MPI, enclosing circle, extreme spread and R50 overlays
- **THEN** the target shows every valid shot of the session with the four overlays from the core group values, and the G key shows the same overlays on the live target

#### Scenario: Centre on MPI
- **WHEN** the composite shows shots at (0, 0) and (4, 0) and the user checks "Centre on MPI" (`web/e2e/ui.spec.ts`)
- **THEN** the drawing has the MPI at the target centre, the shown MPI x is 0, the MPI value stays 2.0 and the enclosing circle stays 4.0, and the choice is kept for this browser

#### Scenario: No composite tab in the Live view
- **WHEN** the user opens the side panel of the Live view (`web/e2e/ui.spec.ts`)
- **THEN** the side panel has the tabs Shots, Statistics and Session graphs and no Composite tab, and the G key still shows the group overlay on the live target

### Requirement: FR-COACH-001 Configurable panel grid with Tablet and Wide presets, saved per client
The Coach view SHALL show its panels in a configurable grid with the layout presets Tablet and Wide. Each client SHALL keep its own layout in `oosst.v1.view.coach.layout`. A panel SHALL use the same component and values as in the Live or History view.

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

#### Scenario: Phase and timer in the session controls
- **WHEN** a timed series runs with 2:05 left, 15 shots left and a closed window that opens in 16 s (`web/e2e/coach.spec.ts`)
- **THEN** the session controls of the Coach view show the phase label, "02:05", "Shots left: 15" and "Window closed · 00:16", with the same text as the timer bar of the Live view

#### Scenario: Move past a panel that does not show
- **WHEN** the station cannot connect a sensor, and the user moves the panel after the sensor panel up one time
- **THEN** the panel is above the next panel of the list, because the move passes the sensor panel too

#### Scenario: Size of the target
- **WHEN** the Coach view shows in a window of 390×844, 820×1180 or 1366×768 px (`web/e2e/coach.spec.ts`)
- **THEN** the target fills the width or the height of its panel, without an empty band above and below it

### Requirement: FR-COACH-002 Camera preview panel with overlays and debug modes
The Coach view SHALL have a camera preview panel with the debug modes raw, mask, edges and roi. Vector overlays SHALL show the detected circle, the calibrated centre, the fps and the confidence. The client SHALL receive the preview stream only while the panel is visible.

Priority: M (Must) · Milestone: M7 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Preview with overlay
- **WHEN** the camera preview panel is visible during a camera session
- **THEN** it shows the preview image with the detected circle, the calibrated centre crosshair, the fps and the confidence, in the debug mode raw, mask, edges or roi

#### Scenario: No stream while hidden
- **WHEN** the user hides the panel or leaves the Coach view
- **THEN** the client closes the preview stream and sets its debug mode to `raw`, and the station counts no preview frames for that client

#### Scenario: Preview of an MJPEG camera
- **WHEN** a session uses a camera with MJPEG 320×240 frames 60 ms apart, and a preview client with 25 fps shares the capture (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** the client gets the bytes of each frame as the camera sent them, and at most once; a client with the width limit 160 gets a JPEG of 160×120 px

#### Scenario: Preview client that does not read
- **WHEN** a preview client that shares the capture of a session does not read its frames
- **THEN** `camera.performance.preview_skipped` of `GET /api/v1/diagnostics` counts each frame that the client does not get, and the counts of lost camera frames do not change

#### Scenario: Closed preview in each browser
- **WHEN** the user opens and closes the preview seven times in Chromium, Firefox or WebKit (`web/e2e/cameraPreview.spec.ts`)
- **THEN** each preview shows a picture, and the browser still has a connection for the next request

#### Scenario: Preview stream that breaks
- **WHEN** the preview stream ends after a picture, for example because the camera or the network is away for a short time (`web/src/previewStream.test.ts`)
- **THEN** the preview opens the stream again and continues
- **AND WHEN** the station refuses the new stream for 5 s, because the camera does not return
- **THEN** the preview shows the reason of the station

### Requirement: FR-COACH-004 Live distance and speed graphs for the current episode
The Coach view SHALL have a live graphs panel that shows the distance from the centre and the speed of the current aiming episode against time. The graphs SHALL show the 10-ring and 9-ring distances as reference lines, and SHALL mark each shot and its control window.

Priority: S (Should) · Milestone: M7 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Graphs with reference lines
- **WHEN** an aiming episode runs and the live graphs panel is visible
- **THEN** the panel scrolls the distance from centre and the speed against time, and shows the 10-ring and 9-ring distances as reference lines

#### Scenario: Shot marker
- **WHEN** a shot is created
- **THEN** the graphs mark the shot time and shade the control window

### Requirement: FR-COACH-005 Notes and quick tags on shots or times
A client SHALL add a note or a quick tag to a shot or to a session time, and SHALL edit and delete it. The station SHALL store each annotation with its author role and client name, and SHALL send each change to every client on the `notes` channel. The quick tags SHALL come from `coach.quick_tags`.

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

#### Scenario: Next note during a slow save
- **WHEN** the user saves the note "grip" and types "next note" before the answer of the station (`web/src/coach/NotesPanel.test.tsx`)
- **THEN** the field keeps "next note" after the answer, and a second press of Save before the answer does not store "grip" two times

#### Scenario: Edit of another note during a slow save
- **WHEN** the user saves the edit of one note and starts the edit of another note before the answer of the station (`web/src/coach/NotesPanel.test.tsx`)
- **THEN** the edit of the other note stays open with its text after the answer

#### Scenario: Quick tags come from the settings schema
- **WHEN** the station has no changed value for `coach.quick_tags`
- **THEN** the panel shows "flinch", "good follow-through", "late", "breathing" and "trigger"

#### Scenario: Notes of the former session
- **WHEN** the session changes from a session with the note "flinch" to a session without notes (`web/src/viewLoads.test.tsx`)
- **THEN** no render of the new session shows the note "flinch"

#### Scenario: Lost connection
- **WHEN** a client loses its connection while it shows the note "flinch", and gets a new connection later (`web/src/viewLoads.test.tsx`)
- **THEN** the client shows the note "flinch" without an interruption, and reads the notes again after the new connection

### Requirement: FR-COACH-006 Sound event log panel with promote and reject
The Coach view SHALL have a sound event log panel. Each row SHALL show the decision, the reason, the level, the similarity and a mini waveform, newest first. The panel SHALL let the user promote a rejected event and reject an accepted shot (FR-SHOT-011).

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
When the user selects a shot in the Coach view, a drawer SHALL show the zoomed target with the shot trace, the timeline lanes, all metrics, the notes, Replay, and Delete or Restore. The drawer SHALL show each change of the shot without a reload.

Priority: M (Must) · Milestone: M7 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Open the drawer
- **WHEN** the user selects a row of the shot table in the Coach view
- **THEN** a drawer opens with a zoomed target and the shot trace, the timeline lanes, all metrics, the notes of the shot, Replay, and Delete or Restore

#### Scenario: Drawer follows the shot
- **WHEN** the drawer is open and the shot changes (rescore, delete, restore)
- **THEN** the drawer shows the new values without a reload

### Requirement: FR-COACH-008 Calibration panel, including last-shot click correction with scope
The Coach view SHALL have a calibration panel with the last-shot click correction, MPI zero and the nudge arrows. Each correction SHALL apply to the scope that the user selects, and every client SHALL show the result.

Priority: M (Must) · Milestone: M7 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Last-shot correction with scope
- **WHEN** the user clicks the true position of the last shot on the panel target with the scope "current series"
- **THEN** the station runs the last-shot correction for that scope, and every client shows the moved shots

#### Scenario: MPI zero
- **WHEN** the user presses MPI zero with the last 5 shots and the scope "from now"
- **THEN** the station runs `calib.mpi_zero`, stores a calibration version, and moves later samples by the MPI offset

#### Scenario: MPI zero after a target swap
- **WHEN** a session has 1 shot on the first target and, after a target swap, 1 shot on the second target, and a client asks for an MPI zero of the last 2 shots or of the first shot (`crates/oosst-station/src/session_actor/tests_zero.rs`)
- **THEN** the station refuses both, because each target has its own zero, and an MPI zero of the last shot uses only the shot on the second target

#### Scenario: MPI zero of the former session
- **WHEN** the panel shows the result of an MPI zero, and another session starts (`web/src/coach/calibrationPanel.test.tsx`)
- **THEN** the panel does not show the result in the new session, also when the answer of the station arrives after the start

#### Scenario: Nudge
- **WHEN** the user presses a nudge arrow on the panel
- **THEN** the zero moves by `calibration.nudge_step_mm` with the selected scope, as on the Live nudge pad
