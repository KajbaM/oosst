## MODIFIED Requirements

### Requirement: FR-PAR-001 Auto-replay after shot
When the live trace of a shot is finished (after the post-shot window), the Live view SHALL wait `live.auto_replay.pause_ms` (default 1000) and then replay the trace of the shot on the live target at `live.auto_replay.speed_pct` (default 100 %). A new aiming episode SHALL stop the replay. Auto-replay SHALL be on by default (`live.auto_replay.enabled`).

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user sets "Auto replay pause (ms)" to 1500 and "Auto-replay rate (%)" to 50, selects "Auto replay", and a shot trace finishes (E2E-16)
- **THEN** the auto-replay starts 1400 ms or more after the trace finished, with the replay speed 0.5

#### Scenario: A new episode stops the replay
- **WHEN** the aim leaves the canvas for the outside hold and comes back during the auto-replay
- **THEN** the new trace starts at the first sample after the return, the replay stops, and the replay position is cleared

### Requirement: FR-PAR-002 Colour-interval model
The core SHALL colour each trace sample by its time relative to the shot with a before-shot colour, an after-shot colour and an ordered list of intervals {begin_ms, end_ms, colour}, where a later interval wins in an overlap. The core SHALL have the presets "OOSST default" and "classic". The option `display.trace_heading_ms` (default 0 = off, maximum 500) SHALL draw the newest part of the live trace at double width.

Priority: M (Must) · Milestone: M5 · Ref: 13 §10.2 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core colours a trace with the shot at 2.0 s and the control time 1 s with the "OOSST default" preset
- **THEN** a sample at 0.999999 s is green, 1.0 s to 1.749999 s yellow, from 1.75 s blue, 2.0 s to 2.999999 s red and from 3.0 s magenta; without a shot every sample is green; and the legend is "Before", "-1 to -0.25 s", "-0.25 to 0 s", "0 to +1 s", "After +1 s"

#### Scenario: Classic preset
- **WHEN** the core colours the same trace with the "classic" preset
- **THEN** the blue band starts at 1.8 s (−0.2 s), every sample after the shot is red, and the last legend entry is "After"

#### Scenario: Custom colour intervals
- **WHEN** the user adds an interval begin_ms -300, end_ms 0 with a colour
- **THEN** the trace uses that colour for samples in the interval, and the preset is saved per client

#### Scenario: Colour-vision-safe palette
- **WHEN** the user selects the CVD palette
- **THEN** every interval colour comes from the CVD-safe palette

#### Scenario: Invalid custom colours
- **WHEN** a custom interval has begin_ms not below end_ms, or a colour that is not a hex colour
- **THEN** the core validation refuses the colour model

### Requirement: FR-PAR-003 Zoom shortcuts
The Live view SHALL zoom to a ring with the number keys (1 to ring 1 … 9 to ring 9, 0 to ring 10), to a ring on a double-click on it, and to a rectangle with Shift + drag. A double-click on the background or Esc SHALL reset the zoom. The browser option "Smooth zoom" (`oosst.v1.view.live.smooth_zoom`, default on) SHALL animate the zoom change.

Priority: S (Should) · Milestone: M5 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user presses 0, then 9, then Esc in the zoom mode `fit_black`
- **THEN** 0 gives the mode `manual` with the ring-10 zoom, 9 gives a smaller zoom, and Esc gives the mode `fit_black` again

#### Scenario: Ring and rubber-band zoom
- **WHEN** the user presses 0 or drags a rectangle
- **THEN** the view zooms smoothly to ring 10 or to the rectangle

#### Scenario: Smooth zoom option and reduced motion
- **WHEN** the browser asks for reduced motion, or the user clears "Smooth zoom"
- **THEN** the zoom changes in one step, and the cleared option is stored as `false` and stays after a reload

### Requirement: FR-PAR-008 Preview mode (toggle)
While preview mode is on, the station SHALL track the aim and draw the trace, SHALL register no shot, and SHALL log each shot sound as a rejection with the reason `preview`. The session timers SHALL keep running in preview mode. `session.preview_mode` SHALL give the start value of the toggle.

Priority: M (Must) · Milestone: M5 · Ref: 12 §2 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user selects "Preview off" in a free-training session and the simulator fires a shot (E2E-15)
- **THEN** the button shows "Preview on" with `aria-pressed` true, the status shows PREVIEW, the trace gets more than 5 points, the shot request gets 409 with `preview`, the session has no shot and 1 or more `preview` rejections, and the Rejected shots list shows `preview`

#### Scenario: Timers run in preview mode
- **WHEN** a 10 m air pistol qualification starts with preview on and a shot arrives at 10 s
- **THEN** the shot is rejected with `preview`, the first phase still ends by time at 900 s, a shot after preview is switched off is created, and preview cannot be switched on while the session is paused

### Requirement: FR-PAR-012 Warn when a correction moves shots by more than the ring-8 scoring…
The core SHALL mark a correction or a zero change as `large` when it moves the shots by more than the ring-8 scoring radius (`S_8`). The UI SHALL then show a warning that tells the user to do the calibration again.

Priority: S (Should) · Milestone: M6 · Ref: 10 §6.6 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the last shot on the 10 m air pistol target with a 4.5 mm pellet is corrected by 24.5 mm in x
- **THEN** the limit is 24.0 mm (ring 8 Ø 43.5 mm, outward gauging), the plan has `large` true, and a correction point that is not finite or 600 mm from the centre is refused

#### Scenario: Warning in the UI
- **WHEN** the correction plan or the zero change has `large` true
- **THEN** the shot correction dialog shows an alert with "larger than the ring-8 radius" and the limit in mm, and the nudge pad shows a warning toast that tells the user to do the calibration again
