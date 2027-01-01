# Live View Specification

## Purpose
The Live view: target and trace drawing, the last-shot card and the shot table, distance mode, session controls, the nudge pad, the phase and timer display, and the live replay. Narrative: `docs/design/13-ui-ux-specification.md` §5.1.

## Requirements

### Requirement: FR-LIVE-001 Live target rendered exactly from its definition, with zoom modes
The Live view SHALL draw the card, the black, the rings, the inner ten ring and the ring numbers from the target definition. The user SHALL be able to hide the rings, the inner ten ring and the numbers. The view SHALL offer the zoom modes `fit_card`, `fit_scoring`, `fit_black` (default), `fit_9` and `auto`, plus a manual zoom.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1, §10.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user selects the zoom modes `fit_card`, `fit_scoring`, `fit_black` and `auto` on the 10 m air pistol target
- **THEN** `fit_scoring` gives the zoom 1, `fit_card` a zoom below 1 and `fit_black` a zoom above 2, and `auto` zooms in for a tight hold and out to below 1.5 for a hold of ±60 mm

#### Scenario: Double-click on a ring
- **WHEN** the user double-clicks outside the rings in the mode `fit_scoring`, then double-clicks the centre of the target
- **THEN** the double-click outside the rings keeps the mode `fit_scoring`, and the double-click on the centre zooms to ring 10 (zoom above 10, mode `manual`)

#### Scenario: Rubber-band zoom
- **WHEN** the user drags a rectangle on the live target
- **THEN** the view zooms to that rectangle with a smooth animation, and a double-click on the background resets the zoom

#### Scenario: Live shot on the live trace
- **WHEN** the user creates a free-training session and selects Simulate shot
- **THEN** the session is RUNNING, the shot table has 1 row, and the shot position is equal to the aim sample at the shot time

#### Scenario: Edited custom target
- **WHEN** a session with a custom target ended, the user makes the black of this target smaller and starts the next session, while the Live view stays open (`web/e2e/modes.spec.ts`)
- **THEN** the Live view draws the new face

#### Scenario: Inner ten ring
- **WHEN** the Live view shows the 10 m air pistol target, then the 10 m air rifle target (`web/src/ringNumbers.test.ts`)
- **THEN** the air pistol target has a dashed ring of 5.0 mm in the 10, and the air rifle target has none, because its inner ten is the 10 dot

#### Scenario: Ring numbers
- **WHEN** the Live view shows the 10 m air pistol target with a scale of 4 units for each mm, then of 12 units for each mm (`web/src/ringNumbers.test.ts`)
- **THEN** the numbers 1 to 9 are in the middle of their ring bands on the four axes, and the 10 shows only at the larger scale

#### Scenario: The user hides the inner ten ring and the numbers
- **WHEN** the user clears "Show inner ten ring" and "Show ring numbers" in the display options (`web/e2e/live.spec.ts`)
- **THEN** the target has no inner ten ring and no numbers, and this browser keeps both values

### Requirement: FR-LIVE-002 Incremental live trace with explicit gaps
The Live view SHALL draw the live trace one sample at a time with the selected colour mode, SHALL break the trace at a pause, a tracking loss or a sequence gap, SHALL draw interpolated pieces dashed, solid or hidden, and SHALL keep the trace until the next episode starts. The ghost trace option SHALL show the previous trace.

Priority: M (Must) · Milestone: M5 · Ref: 13 §10.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** 41 aim samples arrive, a shot at 2.0 s follows, 30 more samples arrive, and the aim then stays outside the canvas for `trace.outside_hold_ms` (1500 ms) and comes back
- **THEN** the trace has 41 points in green before the shot, 71 points in the five time colours after the shot, it keeps these 71 points while the aim waits to leave the canvas, and the next episode starts a new trace at the first sample after the return

#### Scenario: Ghost trace
- **WHEN** a new episode starts after a shot and "Ghost trace" is on
- **THEN** the canvas also draws the 71 points of the previous trace, and the ghost goes away when the user clears "Ghost trace" or after the next shot

#### Scenario: Explicit gaps
- **WHEN** the core trace gets a path break, a sequence gap or an episode end
- **THEN** the samples on the two sides of the break are not connected, and a reset clears the trace

#### Scenario: Interpolated pieces
- **WHEN** 80 samples arrive with one missing sample in each 8 and one sample with the `INTERP_JOIN` flag
- **THEN** the canvas has 11 interpolated segments, and "Interpolated pieces" `solid` draws more trace pixels than `dashed`, and `dashed` more than `hidden`

#### Scenario: Trace smoothing setting
- **WHEN** the user enables trace smoothing
- **THEN** the live trace draws the smoothed polyline from the core and the raw samples stay unchanged

#### Scenario: On-target glow
- **WHEN** the aim point is inside the 10.0 zone and on_target_glow is on
- **THEN** the target shows the glow, and the glow stops when the aim point leaves the 10.0 zone

### Requirement: FR-LIVE-003 Last-shot card, series strip and shot table
The Live view SHALL show a last-shot card with the score, the inner-ten badge, the direction and the aiming time, a series strip with the series total, and a shot table with the Classic columns. Each browser SHALL store its column choice in `oosst.v1.view.live.columns`.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1, §5.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the live session has the shots 10.4 and 10.6 (inner ten), and the metrics of shot 2 have the aiming time 4.2 s
- **THEN** the last-shot card shows "10.6", the X badge, "↙" with "8h" and "4.20", the series strip has 2 shots with the total "21.0" and 1 inner ten, and the shot table has the columns No, D, R, Ts, 10.0%, 10a0%, S1mm/s, S2mm/s and DAmm

#### Scenario: Column choice per browser
- **WHEN** the user adds the column X in "Shot table columns" and then selects "Classic columns"
- **THEN** the X column shows and `oosst.v1.view.live.columns` contains `"x"`, and "Classic columns" removes the X column again; on a screen of 1366 × 900, the footer does not cover the last column of the list

#### Scenario: Last-shot card shows the display number
- **WHEN** the newest valid shot has display_number 3 and record number 4
- **THEN** the last-shot card shows "#03" and the live panel shows "AT SHOT 03"

#### Scenario: Series strip after undo
- **WHEN** the user undoes the last shot of the current series
- **THEN** the series strip shows one shot less and the series total drops by the score of that shot

#### Scenario: Series strip with an excluded shot and a sighter
- **WHEN** a match has a sighter of 5.0, an excluded match shot of 3.0 and match shots of 10.4 and 9.8 (`fr_ses_005_the_series_strip_totals_only_counted_shots`)
- **THEN** the series total and the session total are 20.2, the average is 10.10, and the series has 3 dots

#### Scenario: Long series in the series strip
- **WHEN** the sighters of a final are one series of 40 shots, and the screen is 1366, 820 or 390 px wide (`web/e2e/ui.spec.ts`)
- **THEN** the series strip has 40 dots on some lines, and no dot is outside the strip

### Requirement: FR-LIVE-004 Distance mode for reading from the shooting position
The Live view SHALL have a distance mode (F2 or the Distance mode button) that shows the last score at 72 px or larger, the series total and the timer, with the target canvas at 60 % or more of the screen width and no page scroll.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the last shot is 10.5 at the elapsed time 65 s on a 1600 × 900 screen and the user presses F2
- **THEN** the "Distance view" region shows "10.5" with a font size of 72 px or more and "01:05", the target canvas is at least 60 % of the screen width, the page does not scroll, and the Distance mode button closes the view

### Requirement: FR-LIVE-006 Session controls in the Live view
The Live view SHALL show the session controls that the session state allows: Start and Cancel in CREATED, Undo shot, Sighters on/off, Preview, Next phase, Pause session or Resume, and End session. A control that waits for the first shot SHALL show as disabled, so the shot does not move the other controls.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: The first shot moves no control
- **WHEN** a session runs without a shot, and then the first shot comes
- **THEN** "Undo shot" and "Adjust last shot" show as disabled before the shot and as enabled after it, and "End session" keeps its position

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user selects Pause session, Resume and End session in a running free-training session
- **THEN** the status changes to PAUSED, RUNNING and ENDED

#### Scenario: Undo from the controls
- **WHEN** the user selects "Undo shot" (E2E-04)
- **THEN** the last valid shot is deleted, the shot shows in the deleted rows, and the audit log has an `undo` entry

#### Scenario: Controls follow the session actions
- **WHEN** the snapshot actions allow `sighter` or `next_phase`
- **THEN** the controls show "Sighters off" or "Sighters on" with `aria-pressed`, or "Next phase", and the buttons send `session.sighter` or `session.phase.next`

#### Scenario: Next phase and sighters in a session
- **WHEN** the user selects "Next phase" in the sighting phase of a session, or selects "Sighters off" and then "Sighters on" in free training, and shots come after each step (`web/e2e/modes.spec.ts`)
- **THEN** the timer shows the label of the match phase, the first match shot has the number 1, and only the shots while the toggle was on are sighters

### Requirement: FR-LIVE-007 Calibration nudge pad
The Live view SHALL have a calibration nudge pad (shortcut K) that moves the zero by the selected step in four directions, sets a numeric zero, and sends the change with the selected scope to `POST /api/v1/session/zero`.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user presses K, selects "Nudge up", sets the step 2 mm and the scope `series`, presses Shift+ArrowRight, then enters the zero −1.25 / 3 mm and selects "Set zero"
- **THEN** the station gets a nudge `up` of 0.5 mm with the scope `from_now`, a nudge `right` of 2 mm with the scope `series`, and a `set` change to (−1.25, 3); the pad shows "0.00 / 0.50 mm", "2.00 / 0.50 mm" and "-1.25 / 3.00 mm", and `oosst.v1.view.calibration.nudge_step_mm` is 2

#### Scenario: Large zero change
- **WHEN** the station answers a zero change with `large` true
- **THEN** the "Zero changed" toast is a warning that tells the user to do the calibration again

#### Scenario: Empty zero field
- **WHEN** the user clears "Zero X" and selects "Set zero" (`web/e2e/ui.spec.ts`)
- **THEN** the browser marks the empty field, and the station gets no request

### Requirement: FR-LIVE-008 On-target glow and running aiming-time counter
The Live view SHALL show the on-target glow (option `display.on_target_glow`) while the aim point is inside the 10.0 zone, and the live control window SHALL show the running aiming time "Aiming T" from the core live metrics.

Priority: S (Should) · Milestone: M5 · Ref: 13 §5.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the aim point moves within ±1 mm of the centre of the 10 m air pistol target, then moves to (20, 5) mm, and the user then clears "On-target glow"
- **THEN** the canvas has `data-on-target` true and glow pixels, then `data-on-target` false and no glow pixels, and with the option off the glow does not show inside the 10.0 zone

#### Scenario: Running aiming time
- **WHEN** a live trace is in progress before a shot
- **THEN** the live control window shows "Aiming T" in seconds from the core metric `aiming_time_s` of the trace, and the value freezes at the shot

### Requirement: FR-LIVE-005 Phase and timer display with signals
The Live view SHALL show the phase label, the phase timer (`mm:ss`, and `ss.t` below 10 s) and the remaining shots of the quota. When the client signal choice is `play` or `visual`, the view SHALL show the window state as a green or red full-window frame. Distance mode SHALL keep the timer and the window state visible.

Priority: M (Must) · Milestone: M7 · Ref: 13 §5.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Countdown with tenths
- **WHEN** a timed phase has less than 10 s left
- **THEN** the timer shows the remaining time as `ss.t` with tenths, and above 10 s it shows `mm:ss`

#### Scenario: Remaining shots
- **WHEN** a phase has a shot quota
- **THEN** the timer bar shows the phase label and the remaining shots of the quota

#### Scenario: Window state and light frame
- **WHEN** a window opens and the client signal choice is `play` or `visual`
- **THEN** the client shows a green full-window frame with the label until the window closes, and then a red frame

#### Scenario: Distance mode keeps the timer
- **WHEN** distance mode is on during a timed phase
- **THEN** the timer and the window state stay visible

### Requirement: FR-LIVE-009 Quick replay of the last shot (overlay)
The live target SHALL replay the trace of the last shot on request, on the live target itself, without leaving the live view.

Priority: S (Should) · Milestone: M8 · Ref: 13 §5.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Space replays the last shot
- **WHEN** a shot has a trace and the user presses Space in the live view
- **THEN** the trace of the last shot replays on the live target, and Space again pauses the replay

#### Scenario: Replay button
- **WHEN** the user selects "Replay trace"
- **THEN** the same replay starts

#### Scenario: Auto-replay
- **WHEN** auto-replay is on and the post-shot window and the pause have ended
- **THEN** the replay starts by itself, and a new aiming episode stops it (E2E-16)

### Requirement: FR-LIVE-010 Sighter mark on the target
The target SHALL show a triangle in its top right corner while the next shot is a sighter. For a recorded shot, the target SHALL show the triangle when the selected shot is a sighter. The triangle SHALL invert the colour of the face below it. The name of the target for a screen reader SHALL tell the state.

Priority: S (Should) · Milestone: M8 · Ref: 13 §10.1

#### Scenario: Mark in the Live view
- **WHEN** a free training session starts with sighters, and the user then switches the sighters off
- **THEN** the target shows the triangle, and then it does not

#### Scenario: Contrast on the paper and on the black
- **WHEN** the top right corner of the view is on the paper, and the user then zooms until it is on the black
- **THEN** the triangle is dark on the paper and light on the black

#### Scenario: Recorded shot
- **WHEN** the user selects a sighter in History, and then a practice shot
- **THEN** the target shows the triangle for the sighter only

### Requirement: FR-LIVE-011 Text about the next shot and a rejected shot
While the trace of a shot is held (FR-TRK-002), the Live view SHALL tell the user to move the aim off the target before the next shot. While the aim is off the target, it SHALL show the elapsed and the necessary time. After this time, it SHALL tell that the next shot can come. The list of the rejected shots SHALL show the newest one, with its reason as a text, and SHALL give the number of the older ones.

Priority: M (Must) · Milestone: M8 · Ref: 08 §7 · Origin: `target-exit-text`

#### Scenario: Aim stays on the target
- **WHEN** the follow-through of a shot has ended and the aim is still on the target
- **THEN** the trace state shows "NEXT SHOT: FIRST MOVE THE AIM OFF THE TARGET"

#### Scenario: Aim leaves the target
- **WHEN** the aim is off the target for 0.7 s with `trace.outside_hold_ms` = 1500
- **THEN** the trace state shows "OFF THE TARGET 0.7 / 1.5 s", and after 1.5 s it shows "READY FOR THE NEXT SHOT"

#### Scenario: Shot too early
- **WHEN** a sound comes while the aim is still on the target after a shot
- **THEN** the list Rejected shots shows "Not aiming" and "Move aim outside the target and return before the next shot"

#### Scenario: Many rejected shots
- **WHEN** three shots are rejected, for example dry shots in a preparation phase that accepts no shots (`web/src/RejectedShots.test.tsx`)
- **THEN** the list shows the newest one and "Older (2)", and after a click on this text it shows all three, each with its button
