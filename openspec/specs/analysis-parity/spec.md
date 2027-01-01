# Analysis Parity Specification

## Purpose
Analysis features that match those of established optical shooting trainers (FR-PAR ids): auto-replay, trace colours, zoom, preview mode, scope graphs, model compare and the PDF report. Parity analysis: `docs/design/03-analysis-feature-set.md`.

## Requirements

### Requirement: FR-PAR-001 Auto-replay after shot
When the live trace of a shot is finished (after the post-shot window), the Live view SHALL wait `live.auto_replay.pause_ms` (default 1000) and then replay the trace of the shot on the live target at `live.auto_replay.speed_pct` (default 100 %). A new aiming episode SHALL stop the replay. Auto-replay SHALL be on by default (`live.auto_replay.enabled`).

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user sets "Auto replay pause (ms)" to 1500 and "Auto-replay rate (%)" to 50, selects "Auto replay", and a shot trace finishes (E2E-16)
- **THEN** the auto-replay starts 1400 ms or more after the trace finished, with the replay speed 0.5

#### Scenario: A new episode stops the replay
- **WHEN** the aim leaves the canvas for the outside hold and comes back during the auto-replay
- **THEN** the new trace starts at the first sample after the return, the replay stops, and the replay position is cleared

#### Scenario: The first picture of a new episode
- **WHEN** the first sample of a new episode arrives while a replay plays (`web/src/TargetView.test.tsx`)
- **THEN** the first picture of the new episode shows its complete trace without a replay position, and a late animation frame of the former replay changes nothing

### Requirement: FR-PAR-002 Colour-interval model
The core SHALL colour each trace sample by its time relative to the shot with a before-shot colour, an after-shot colour and an ordered list of intervals {begin_ms, end_ms, colour}, where a later interval wins in an overlap. The core SHALL have one preset, "OOSST default". A stored preset value `classic` SHALL load as "OOSST default" (`21` Q-UX-2).

Priority: M (Must) · Milestone: M5 · Ref: 13 §10.2 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core colours a trace with the shot at 2.0 s and the control time 1 s with the "OOSST default" preset
- **THEN** a sample at 0.999999 s is green, 1.0 s to 1.749999 s yellow, from 1.75 s blue, 2.0 s to 2.999999 s red and from 3.0 s magenta; without a shot every sample is green; and the legend is "Before", "-1 to -0.25 s", "-0.25 to 0 s", "0 to +1 s", "After +1 s"

#### Scenario: Classic preset
- **WHEN** the station loads stored settings with `display.trace_color_preset` = `classic`, or a client has `oosst.v1.view.live.trace_palette` = `classic` in localStorage
- **THEN** the trace uses the "OOSST default" preset (blue from −0.25 s, magenta after +1 s), the station saves `oosst_default` from then on and logs the migration, and the "Trace colors" select offers no `classic` option

#### Scenario: Custom colour intervals
- **WHEN** the user adds an interval begin_ms -300, end_ms 0 with a colour
- **THEN** the trace uses that colour for samples in the interval, and the preset is saved per client

#### Scenario: Colour-vision-safe palette
- **WHEN** the user selects the CVD palette
- **THEN** every interval colour comes from the CVD-safe palette

#### Scenario: Invalid custom colours
- **WHEN** a custom interval has begin_ms not below end_ms, or a colour that is not a hex colour
- **THEN** the core validation refuses the colour model

#### Scenario: Trace heading
- **WHEN** `display.trace_heading_ms` is above 0 (default 0 = off, maximum 500)
- **THEN** the newest part of the live trace of that length is drawn at double width

### Requirement: FR-PAR-003 Zoom shortcuts
The Live view SHALL zoom to a ring with the number keys (1 to ring 1 … 9 to ring 9, 0 to ring 10), to a ring on a double-click on it, and to a rectangle with Shift + drag. A double-click on the background or Esc SHALL reset the zoom. The browser option "Smooth zoom" (`oosst.v1.view.live.smooth_zoom`, default on) SHALL animate the zoom change. Only the main mouse button SHALL drag.

Priority: S (Should) · Milestone: M5 · Ref: 13 §5.1 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user presses 0, then 9, then Esc in the zoom mode `fit_black`
- **THEN** 0 gives the mode `manual` with the ring-10 zoom, 9 gives a smaller zoom, and Esc gives the mode `fit_black` again

#### Scenario: Ring and rubber-band zoom
- **WHEN** the user presses 0 or drags a rectangle
- **THEN** the view zooms smoothly to ring 10 or to the rectangle

#### Scenario: Smooth zoom option and reduced motion
- **WHEN** the browser asks for reduced motion, or the user clears "Smooth zoom"
- **THEN** the zoom changes in one step, and the cleared option is stored as `false` and stays after a reload

#### Scenario: Other mouse buttons
- **WHEN** the user drags the target with the right or the middle mouse button, or clicks with the right button in the shot correction mode
- **THEN** the view and the shot point do not move

### Requirement: FR-PAR-008 Preview mode (toggle)
While preview mode is on, the station SHALL track the aim and draw the trace, SHALL register no shot, and SHALL log each shot sound as a rejection with the reason `preview`. The session timers SHALL keep running in preview mode. `session.preview_mode` SHALL give the start value of the toggle.

Priority: M (Must) · Milestone: M5 · Ref: 12 §2 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user selects "Preview off" in a free-training session and the simulator fires a shot (E2E-15)
- **THEN** the button shows "Preview on" with `aria-pressed` true, the status shows PREVIEW, the trace gets more than 5 points, the shot request gets 409 with `preview`, the session has no shot and 1 or more `preview` rejections, and the Rejected shots list shows "Preview mode"

#### Scenario: Timers run in preview mode
- **WHEN** a 10 m air pistol qualification starts with preview on and a shot arrives at 10 s
- **THEN** the shot is rejected with `preview`, the first phase still ends by time at 900 s, a shot after preview is switched off is created, and preview cannot be switched on while the session is paused

#### Scenario: Preview at the shot time
- **WHEN** the preview is on from 2 s to 6 s, and the decisions of a shot at 1 s and of a shot at 4 s come after these changes, or the user promotes the sound of 4 s after 6 s
- **THEN** the shot at 1 s counts, and the engine refuses the shot at 4 s with `preview`

#### Scenario: Preview in a paused and in an ended session
- **WHEN** the user pauses a session with preview mode on, resumes it, and ends it (E2E-15)
- **THEN** the paused session shows the PREVIEW sign without the button, and the ended session shows neither the sign nor the button

### Requirement: FR-PAR-011 Expose the camera's power-line-frequency control
The camera settings SHALL expose the power-line-frequency control of the camera. The station SHALL detect a brightness modulation of the frame means at 100 Hz or 120 Hz and SHALL warn when its amplitude is at least `ui.footer.flicker_warn_pct` (default 2 %) of the mean brightness. A movement of the camera under a steady light SHALL NOT give this warning.

Priority: S (Should) · Milestone: M6 · Ref: 06 §5.3 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a simulated light modulates by 5 % at 120 Hz and a camera session runs at 100 fps (`crates/oosst-station/tests/flicker.rs`)
- **THEN** the camera performance reports `light_hz` 120, `alias_hz` 20 ± 0.5, an amplitude of 3 % to 6 % and `warn` true, and the readiness camera item is `warn`; with a steady light the report has `warn` false

#### Scenario: Aliases and hidden flicker
- **WHEN** the core detector gets 2 s of frame means (`crates/oosst-core/src/vision/flicker.rs`)
- **THEN** 5 % at 100 Hz seen at 90 fps gives the alias 10 Hz and 5.0 % ± 0.2 %, 3 % at 120 Hz at 250 fps gives 3.0 % ± 0.2 %, 100 Hz at 100 fps is not visible and does not warn, and less than 1 s or 32 frames gives no report

#### Scenario: The gun moves under a steady light
- **WHEN** the frame mean goes from 60 to 150 in 0.2 s to 1 s, because the gun comes up, at real rates such as 29.97, 60.2, 99.8 or 120.2 fps (`crates/oosst-core/src/vision/flicker.rs`)
- **THEN** no report has `warn` true; a light that modulates by 5 % during the same lift gives `warn` true and 5 % ± 0.5 %

#### Scenario: Warning text
- **WHEN** the camera performance has a flicker warning (`web/e2e/live.spec.ts`, `web/src/readiness.test.ts`)
- **THEN** the camera page and the readiness checklist say "The light flickers at 100 Hz (4.2 % brightness change). Use flicker-free light, or set Power Line Frequency in the camera controls."

#### Scenario: Power-line-frequency control
- **WHEN** the user selects "60 Hz" for "Power Line Frequency" in the camera controls of the simulated camera (`web/e2e/devices.spec.ts`)
- **THEN** the station writes the control and reads the value back

### Requirement: FR-PAR-012 Large-correction warning
The core SHALL mark a correction or a zero change as `large` when it moves the shots by more than the ring-8 scoring radius (`S_8`). The UI SHALL then show a warning that tells the user to do the calibration again.

Priority: S (Should) · Milestone: M6 · Ref: 10 §6.6 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the last shot on the 10 m air pistol target with a 4.5 mm pellet is corrected by 24.5 mm in x
- **THEN** the limit is 24.0 mm (ring 8 Ø 43.5 mm, outward gauging), the plan has `large` true, and a correction point that is not finite or 600 mm from the centre is refused

#### Scenario: Warning in the UI
- **WHEN** the correction plan or the zero change has `large` true
- **THEN** the shot correction dialog shows an alert with "larger than the ring-8 radius" and the limit in mm, and the nudge pad shows a warning toast that tells the user to do the calibration again

### Requirement: FR-PAR-019 Station lane name and number
The station SHALL have a lane name (`station.lane_name`, default the host name) and a lane number (`station.lane_number`). Every client SHALL show them in the top bar. Each session SHALL store the values that were set at its start.

Priority: S (Should) · Milestone: M7 · Ref: 14 §7 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Lane in the UI
- **WHEN** `station.lane_name` is "Lane A" and `station.lane_number` is 3
- **THEN** the top bar of every client shows "Lane A · 3", and `welcome.data.station` has the name and the number

#### Scenario: Default lane name
- **WHEN** `station.lane_name` is null
- **THEN** the station uses the host name as the lane name

#### Scenario: Lane stored with the session
- **WHEN** a session starts
- **THEN** the session stores the lane name and number of that time, and History shows them for the session after a later lane change

### Requirement: FR-PAR-009 "Ultra-sensitive" audio preset for very quiet dry-fire clicks
The audio settings SHALL have the preset `ultra_sensitive` for very quiet dry-fire clicks. The preset SHALL lower the detection thresholds and SHALL force on the gates G4 (aiming context) and G6 (fingerprint). A change of one of its values SHALL set the preset to `custom`.

Priority: S (Should) · Milestone: M7 · Ref: 09 §5 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Preset bundle
- **WHEN** the user selects the audio preset `ultra_sensitive`
- **THEN** `abs_threshold_db` is −50, `snr_margin_db` is 12, `max_rise_ms` is 5, and G4 and G6 are forced on

#### Scenario: Quiet clicks are detected
- **WHEN** dry-fire clicks at −45 dBFS come with the `ultra_sensitive` preset while the shooter aims
- **THEN** each click is an accepted shot, and with the `standard` preset no click is a candidate

#### Scenario: Edit switches to custom
- **WHEN** the user changes one value of the bundle
- **THEN** the preset becomes `custom`

#### Scenario: Threshold or refractory time of the Sound page
- **WHEN** the preset is `standard` and the user moves the threshold or changes the refractory time on the Sound page (`crates/oosst-station/tests/settings_sources.rs`)
- **THEN** the preset becomes `custom`, so the user can select `standard` again to get its values back, and a request with the same values keeps the preset

### Requirement: FR-PAR-010 Plain black disc style of the target print
The target print tool SHALL have the style "plain black disc". In this style the black area is one solid disc, with no ring lines, numbers, white dot or aiming lines inside it. Ring lines outside the black area SHALL be an option. "Plain black disc" SHALL be the default style, because it makes detection more robust.

Priority: M (Must) · Milestone: M8 · Ref: 13 §9 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Plain black disc is the default
- **WHEN** a client opens the target print tool for the first time
- **THEN** the style is "plain black disc"

#### Scenario: Nothing inside the black area
- **WHEN** the user exports 25 m Rapid Fire Pistol in the style "plain black disc"
- **THEN** the export has one filled black disc of 500 · k mm, and no white line, ring line or aiming line inside it

#### Scenario: Ring lines outside the black are an option
- **WHEN** the user exports 10 m Air Pistol in the style "plain black disc" with "ring lines outside the black" on
- **THEN** the export has the ring lines of rings 1 to 6 and no ring line inside the black disc
- **AND WHEN** the option is off
- **THEN** the export has only the black disc, the card outline, the centre marks, the rulers and the footer

#### Scenario: Full official target
- **WHEN** the user selects the style "full official target"
- **THEN** the export has every ring of the definition, with white ring lines inside the black area and the white parts of the definition, such as the 10-dot or the white aiming lines

#### Scenario: Scoring does not depend on the style
- **WHEN** the user practises on a target printed in either style
- **THEN** scores come from the target geometry in nominal mm, with the same values for both styles

### Requirement: FR-PAR-004 All traces view
History SHALL overlay the traces of every valid shot of a scope: the series of the selected shot, the phase of the selected shot, or the whole session. The traces SHALL use the same window, position modes, colours and legend as the shot compare (FR-REP-004).

Priority: M (Must) · Milestone: M8 · Ref: 13 §6.1 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: All traces of the session
- **WHEN** the user selects All traces with the scope "Session" in a session with 12 valid shots and 1 deleted shot
- **THEN** the target shows 12 traces, and the deleted shot has no trace

#### Scenario: All traces of a series
- **WHEN** the user selects All traces with the scope "Series" while shot 13 of series 2 is selected
- **THEN** the target shows the traces of the valid shots of series 2 only

#### Scenario: Leave the overlay
- **WHEN** the user selects "Single trace"
- **THEN** the target shows the replay of the selected shot again

#### Scenario: Long session
- **WHEN** the user selects All traces with the scope "Session" in a session with 250 valid shots (`web/src/traceRead.test.ts`)
- **THEN** History reads the traces with more than one request, and the target shows 250 traces

### Requirement: FR-PAR-007 Session info panel with a selectable scope
History SHALL show a session info panel with every value of docs/11 §4, the best and the worst shot, the score SD and the pace, for a scope that the user selects: the session, one series, one phase, or the shots ticked for the compare. The History session page SHALL show these values only in this panel.

Priority: M (Must) · Milestone: M8 · Ref: 11 §4 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: All fields
- **WHEN** the user opens the info panel of a session with valid shots and metrics
- **THEN** it shows n, the integer and decimal totals, the decimal and integer averages, the inner tens, the MPI with its offset and direction, ES, MR, R50, SD x, SD y and radial SD, the MEC radius, `ef_shots`, `ef_trace`, aim stability, aim accuracy, the duration, the average time per shot and the interval stability

#### Scenario: Series scope
- **WHEN** the user selects the scope "Series 2"
- **THEN** every value of the panel uses only the valid shots of series 2

#### Scenario: Names of the phases
- **WHEN** a session of a mode with the phases "Preparation & sighting" and "Match" has shots in both phases (`web/src/statsScope.test.ts`)
- **THEN** the scope list has "Phase 2 (Match)" and "Phase 2 (Match), Match series 1", and the phase table shows "2 (Match)"; a session without these names shows only the numbers

#### Scenario: Ticked shots scope
- **WHEN** the user ticks shots 1, 3 and 5 and selects the scope "Ticked shots"
- **THEN** the panel shows n = 3 and the values of those three shots

#### Scenario: Empty scope
- **WHEN** the selected scope has no valid shot
- **THEN** the panel says that the scope has no shots

#### Scenario: Totals in one place
- **WHEN** the user opens a saved session with 127 shots and the decimal total 1219.4 in History (`web/e2e/history.spec.ts`)
- **THEN** the text "1219.4" shows once in the session analysis, in the info panel (the session list keeps the total of each session, and the series and phase tables keep the total of each row); the header shows the title, the date and the discipline; the info panel shows the best shot, the worst shot, the score SD and the pace (the average time per shot)

#### Scenario: Each value one time in Live and Coach
- **WHEN** the user opens the statistics of the Live view or of the Coach view (`web/src/SessionStats.test.tsx`)
- **THEN** the tiles show the main values, and the info panel below them shows only the other values, for example the MPI and R50

#### Scenario: Result scope
- **WHEN** a session has sighters and match shots
- **THEN** the panel first shows the scope "Result (Match shots)" with the total of the session list, and the scope "Session" has all valid shots

### Requirement: FR-PAR-005 scope graphs
History SHALL show, for the shots of the statistics scope, the scope graphs Distance (mean R, X, Y), Coordination, Shift, Speed, Intervals and Probability, with scope-averaged curves and estimates from the core (docs/11 §5). A mean curve SHALL have no value where fewer than half of the shots have a sample.

Priority: M (Must) · Milestone: M8 · Ref: 11 §5 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Mean distance curve
- **WHEN** two shots are each stationary for 2 s before the shot, one at (1, 0) mm and one at (3, 0) mm
- **THEN** the mean R curve is 2.0 at each offset from −2000 to 0 ms, and n is 2 at each of these offsets

#### Scenario: Shots without samples at an offset
- **WHEN** one shot has samples from −2000 ms and the other only from −500 ms
- **THEN** the mean at −1000 ms uses only the first shot, and n is 1 there

#### Scenario: Few shots at the edge of the window
- **WHEN** one of three shots has samples at −1000 ms (`crates/oosst-core/src/metrics/scope.rs`)
- **THEN** the mean curves and the mean shift curve have no value there, and n is 1

#### Scenario: A trace that ends one frame early
- **WHEN** the last samples of three shots are at 500, 490 and 480 ms, with a sample each 10 ms (`crates/oosst-core/src/metrics/scope.rs`)
- **THEN** n is 3 at each offset, and the mean uses all three shots up to 500 ms

#### Scenario: Mean shift curve
- **WHEN** the shift curves of two shots score 109 and 101 at Δ = −500 ms
- **THEN** the mean shift curve is 105 (10.5) at Δ = −500 ms

#### Scenario: Probability without dispersion
- **WHEN** σ_ammo is 0 and the scope has shots that score 10, 10 and 9
- **THEN** the expected total is 29.0, and the shares are 10: 66.7 % and 9: 33.3 %

#### Scenario: Order of the shares
- **WHEN** the user opens the Probability graph with the scores 10, 9 and 7 (`web/src/scopeGraphData.test.ts`, `web/e2e/scopeGraphs.spec.ts`)
- **THEN** the bars go from 7 to 10, and the legend shows the score and the share below the pointer

#### Scenario: Probability is deterministic
- **WHEN** the probability is computed two times with σ_ammo = 2 mm and 10 000 samples per shot
- **THEN** both results are the same (A15)

#### Scenario: Graph tabs
- **WHEN** the user opens the scope graphs panel and selects each tab
- **THEN** the panel shows the Distance, Coordination, Shift, Speed, Intervals and Probability graph for the statistics scope

#### Scenario: Session with a target swap
- **WHEN** a session has shot 1 on the precision target and shots 2 and 3 on the rapid fire target, the user opens the Probability graph, and then selects shot 1 (`web/src/historyLoads.test.tsx`)
- **THEN** the graphs first use shots 2 and 3 with the rapid fire target, then shot 1 with the precision target, and name the target

### Requirement: FR-PAR-006 Compare with model
History SHALL let the user select another saved session as a model, and SHALL show the model's scope curves (all its valid shots) as a second series on the Distance, Coordination, Shift and Speed graphs.

Priority: S (Should) · Milestone: M8 · Ref: 11 §5 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Model overlay
- **WHEN** the user selects the session "Best qualification" as the model on the Distance graph
- **THEN** the graph shows the mean R of the current scope and the mean R of the model session, with the model named in the legend

#### Scenario: No model
- **WHEN** the model select is "None"
- **THEN** the graphs show only the current scope

#### Scenario: Graphs without a model curve
- **WHEN** a model is selected and the user opens the Intervals or the Probability graph
- **THEN** that graph shows only the current scope

### Requirement: FR-PAR-014 Shift what-if per session
The station SHALL change the shot delay of a stored session after the fact, for one fire kind or for all audio shots: each audio shot of that scope moves by the change of the delay, its position comes from the stored samples at the new time, and the scores, totals and metrics are derived again with an audit entry per changed shot.

Priority: S (Should) · Milestone: M8 · Ref: 09 §6.1 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Delay change moves the shots
- **WHEN** a stored session used a delay of 0 µs and the owner sets 20 000 µs for all audio shots
- **THEN** each audio shot time is 20 ms later, its position is the stored aim at that time, its score is computed again, and the session stores `shot_delays_us` with `dry` and `live` 20000

#### Scenario: Audit and totals
- **WHEN** the delay change moves two shots to other scores
- **THEN** the audit has a rescore entry for each of the two shots, and the session totals use the new scores

#### Scenario: Shots without audio or samples
- **WHEN** a shot has no sound onset, or no stored sample at the new time
- **THEN** the shot keeps its time and position, and the answer lists it as skipped

#### Scenario: Refused requests
- **WHEN** the session is active, the delay is outside −20 000 to 20 000 µs, or `fire_kind` is not `dry` or `live`
- **THEN** the station answers 409 for the active session and 400 for the delay or the fire kind, and changes nothing

#### Scenario: History control
- **WHEN** the owner enters 20000 µs in the History "Shot delay" control of the fire kind `live` and applies it
- **THEN** the History view shows the moved shots and the new scores

#### Scenario: Empty delay field
- **WHEN** the user clears the "Shot delay" field of a stored session with a delay of 1000 µs (`web/src/historySession.test.tsx`)
- **THEN** the button that applies the delay is off, and it is on when the user types 0

#### Scenario: Delay of one fire kind
- **WHEN** a stored session has dry and live shots and the owner sends `POST /api/v1/sessions/{id}/shot-delay` with `delay_us` 20000 and `fire_kind` `live` (`crates/oosst-station/src/history/tests.rs`)
- **THEN** only the live shots move, the dry shots are not in the answer, the session stores `shot_delays_us.live` 20000, and History shows one delay input for each fire kind of the session

#### Scenario: Older session with one delay
- **WHEN** a session stored before this change has `shot_delay_us` 1000 and the fire mode `air`
- **THEN** its shots have the fire kind `live`, the stored delay of each fire kind reads as 1000, and a change for `live` moves all its audio shots

#### Scenario: Skipped shot and the next change
- **WHEN** a change to 15 000 µs skips a shot, because it has no stored sample at the new time, and the owner then sets 0 µs
- **THEN** the other shots move back and the skipped shot keeps its time, and History shows the number of moved and skipped shots

#### Scenario: Edit after a delay change
- **WHEN** the user ends a session, sets the shot delay to 4000 µs in History and then edits the session (`crates/oosst-station/src/session_actor/tests_live_metrics.rs`)
- **THEN** the stored session still has `shot_delays_us` 4000

#### Scenario: History shows the delay in use
- **WHEN** a stored session used the setting `shot.delay_us.live` 4000 and no delay change came after it
- **THEN** the session detail has `shot_delays_us.live` 4000, and the "Shot delay" control of the fire kind `live` shows 4000

### Requirement: FR-PAR-015 PDF report with selectable sections
History SHALL make a PDF session report with selectable sections: general information, all shots on one target, series with shot details, the graphs and the coach notes.

Priority: S (Should) · Milestone: M8 · Ref: 13 §8 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Selected sections
- **WHEN** the user selects "Report (PDF)" in the Export menu, clears "Graphs" and downloads
- **THEN** the PDF has the general information, all shots on one target, the series with shot details and the coach notes, and no graphs

#### Scenario: Shots outside the target card
- **WHEN** a session has a shot 400 mm above the centre of the target (`web/src/report/sessionReport.test.ts`)
- **THEN** the report draws nothing outside the area of the target picture, and a line below the picture has the number of the shots outside it

#### Scenario: Shots outside their time window
- **WHEN** a session has a shot outside its time window, and the policy of the phase counts it as 0 (`web/src/report/reportData.test.ts`)
- **THEN** the shot table of the report shows its score with `* (0)`, and a line below the table explains the mark; with the policy `flag`, the mark is `*`

#### Scenario: Numbers from the core
- **WHEN** the report shows totals, series scores, the MPI, the extreme spread, the moving average and the correlation
- **THEN** each value comes from the core (`session_statistics_json`, `group_summary_json`, `correlation_json`) and scores are formatted from tenths

#### Scenario: Trend of two shots
- **WHEN** a session has two shots, and the report has the section "Graphs" (`web/src/report/sessionReport.test.ts`)
- **THEN** the score trend shows the two shots and the dashed line of the moving average between them

#### Scenario: Long tables
- **WHEN** a series table does not fit on the page
- **THEN** it continues on the next page with its header again, and each page has a footer with the title, the page number and the OOSST version; a title that is too long for the line ends with `…`

#### Scenario: Section choice per browser
- **WHEN** the user changes the section choice
- **THEN** the choice is stored in `oosst.v1.view.history.report_sections` for this browser

#### Scenario: Long notes and special letters
- **WHEN** a coach note is longer than one line, or a text has letters such as `č`, `š`, `ž` or `€`
- **THEN** the report shows the complete note with line breaks inside the margins, and it prints these letters

#### Scenario: Many metric columns
- **WHEN** the shot table shows 40 metrics, and the user downloads the report (`fr_par_015_many_metric_columns_do_not_overlap`)
- **THEN** the series table continues in more parts below the first part, each part starts with the shot number, and no text is on another text
