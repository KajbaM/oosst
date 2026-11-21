# Analysis Parity Specification

## Purpose
Requirements for the analysis feature set. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-PAR-001 Auto-replay after shot
The system SHALL satisfy this requirement: **Auto-replay after shot:** after the post-shot window plus `live.auto_replay.pause_ms` (default 1000), replay the shot's trace in the Live target at `live.auto_replay.speed_pct` (default 100 %). It can be interrupted by a new aiming episode. On by default in the Live view.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-PAR-002 Colour-interval model
The system SHALL satisfy this requirement: **Colour-interval model:** before-shot colour, after-shot colour and an ordered list of intervals {begin_ms, end_ms, colour} relative to the shot. Presets "OOSST default" and "classic". Optional trace-heading highlight of the last `display.trace_heading_ms` (default 0 = off; classic style 100 ms).

Priority: M (Must) · Milestone: M5 · Ref: 13 §10.2 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Custom colour intervals
- **WHEN** the user adds an interval begin_ms -300, end_ms 0 with a colour
- **THEN** the trace uses that colour for samples in the interval, and the preset is saved per client

#### Scenario: Colour-vision-safe palette
- **WHEN** the user selects the CVD palette
- **THEN** every interval colour comes from the CVD-safe palette

### Requirement: FR-PAR-003 Zoom shortcuts
The system SHALL satisfy this requirement: Zoom shortcuts: number keys zoom to rings (1 → ring 1 … 9 → ring 9, 0 → ring 10). Double-click a ring to zoom to it. Rubber-band zoom. Reset with double-click on the background or Esc. "Smooth zoom" animation option.

Priority: S (Should) · Milestone: M5 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Ring and rubber-band zoom
- **WHEN** the user presses 0 or drags a rectangle
- **THEN** the view zooms smoothly to ring 10 or to the rectangle

### Requirement: FR-PAR-008 Preview mode (toggle)
The system SHALL satisfy this requirement: **Preview mode** (toggle): tracking and trace display run, but no shots are registered (sounds logged with reason `preview`). For setup and hold practice.

Priority: M (Must) · Milestone: M5 · Ref: 12 §2 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-PAR-011 Expose the camera's power-line-frequency control
The system SHALL satisfy this requirement: Expose the camera's power-line-frequency control. Detect brightness modulation (frame-to-frame mean-intensity oscillation at 100/120 Hz aliases) and warn about flickering light.

Priority: S (Should) · Milestone: M6 · Ref: 06 §5.3 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-PAR-012 Warn when a correction moves shots by more than the ring-8 scoring…
The system SHALL satisfy this requirement: Warn when a correction moves shots by more than the ring-8 scoring radius: suggest re-running calibration instead.

Priority: S (Should) · Milestone: M6 · Ref: 10 §6.6 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-PAR-019 Station lane / firing-point name and number, shown in the UI and…
The system SHALL satisfy this requirement: Station **lane / firing-point** name and number, shown in the UI and stored with sessions (prepares for multi-station).

Priority: S (Should) · Milestone: M7 · Ref: 14 §7 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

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
The system SHALL satisfy this requirement: **"Ultra-sensitive" audio preset** for very quiet dry-fire clicks: lower thresholds; relies on the G4 aiming context and the fingerprint.

Priority: S (Should) · Milestone: M7 · Ref: 09 §5 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Preset bundle
- **WHEN** the user selects the audio preset `ultra_sensitive`
- **THEN** `abs_threshold_db` is −50, `snr_margin_db` is 12, `max_rise_ms` is 5, and G4 and G6 are forced on

#### Scenario: Quiet clicks are detected
- **WHEN** dry-fire clicks at −45 dBFS come with the `ultra_sensitive` preset while the shooter aims
- **THEN** each click is an accepted shot, and with the `standard` preset no click is a candidate

#### Scenario: Edit switches to custom
- **WHEN** the user changes one value of the bundle
- **THEN** the preset becomes `custom`

### Requirement: FR-PAR-010 Target print option "plain black disc" (no ring lines or numbers…
The target print tool SHALL have the style "plain black disc". In this style the black area is one solid disc, with no ring lines, numbers, white dot or aiming lines inside it. Ring lines outside the black area SHALL be an option. "Plain black disc" SHALL be the default style, because it makes detection more robust.

Priority: M (Must) · Milestone: M8 · Ref: 13 §9 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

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

Priority: M (Must) · Milestone: M8 · Ref: 13 §6.1 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: All traces of the session
- **WHEN** the user selects All traces with the scope "Session" in a session with 12 valid shots and 1 deleted shot
- **THEN** the target shows 12 traces, and the deleted shot has no trace

#### Scenario: All traces of a series
- **WHEN** the user selects All traces with the scope "Series" while shot 13 of series 2 is selected
- **THEN** the target shows the traces of the valid shots of series 2 only

#### Scenario: Leave the overlay
- **WHEN** the user selects "Single trace"
- **THEN** the target shows the replay of the selected shot again

### Requirement: FR-PAR-007 Session info panel with all fields of 11 §4 (session info…
History SHALL show a session info panel with every value of docs/11 §4 for a scope that the user selects: the session, one series, one phase, or the shots ticked for the compare.

Priority: M (Must) · Milestone: M8 · Ref: 11 §4 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: All fields
- **WHEN** the user opens the info panel of a session with valid shots and metrics
- **THEN** it shows n, the integer and decimal totals, the decimal and integer averages, the inner tens, the MPI with its offset and direction, ES, MR, R50, SD x, SD y and radial SD, the MEC radius, `ef_shots`, `ef_trace`, aim stability, aim accuracy, the duration, the average time per shot and the interval stability

#### Scenario: Series scope
- **WHEN** the user selects the scope "Series 2"
- **THEN** every value of the panel uses only the valid shots of series 2

#### Scenario: Ticked shots scope
- **WHEN** the user ticks shots 1, 3 and 5 and selects the scope "Ticked shots"
- **THEN** the panel shows n = 3 and the values of those three shots

#### Scenario: Empty scope
- **WHEN** the selected scope has no valid shot
- **THEN** the panel says that the scope has no shots

### Requirement: FR-PAR-005 scope graphs
History SHALL show, for the shots of the statistics scope, the scope graphs Distance (mean R, X, Y), Coordination, Shift, Speed, Intervals and Probability, with scope-averaged curves and estimates from the core (docs/11 §5).

Priority: M (Must) · Milestone: M8 · Ref: 11 §5 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Mean distance curve
- **WHEN** two shots are each stationary for 2 s before the shot, one at (1, 0) mm and one at (3, 0) mm
- **THEN** the mean R curve is 2.0 at each offset from −2000 to 0 ms, and n is 2 at each of these offsets

#### Scenario: Shots without samples at an offset
- **WHEN** one shot has samples from −2000 ms and the other only from −500 ms
- **THEN** the mean at −1000 ms uses only the first shot, and n is 1 there

#### Scenario: Mean shift curve
- **WHEN** the shift curves of two shots score 109 and 101 at Δ = −500 ms
- **THEN** the mean shift curve is 105 (10.5) at Δ = −500 ms

#### Scenario: Probability without dispersion
- **WHEN** σ_ammo is 0 and the scope has shots that score 10, 10 and 9
- **THEN** the expected total is 29.0, and the shares are 10: 66.7 % and 9: 33.3 %

#### Scenario: Probability is deterministic
- **WHEN** the probability is computed two times with σ_ammo = 2 mm and 10 000 samples per shot
- **THEN** both results are the same (A15)

#### Scenario: Graph tabs
- **WHEN** the user opens the scope graphs panel and selects each tab
- **THEN** the panel shows the Distance, Coordination, Shift, Speed, Intervals and Probability graph for the statistics scope

### Requirement: FR-PAR-006 Compare with model
History SHALL let the user select another saved session as a model, and SHALL show the model's scope curves (all its valid shots) as a second series on the Distance, Coordination, Shift and Speed graphs.

Priority: S (Should) · Milestone: M8 · Ref: 11 §5 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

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
The station SHALL change the shot delay of a stored session after the fact: each audio shot moves by the change of the delay, its position comes from the stored samples at the new time, and the scores, totals and metrics are derived again with an audit entry per changed shot.

Priority: S (Should) · Milestone: M8 · Ref: 09 §6.1 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Delay change moves the shots
- **WHEN** a stored session used a delay of 0 µs and the owner sets 20 000 µs
- **THEN** each audio shot time is 20 ms later, its position is the stored aim at that time, its score is computed again, and the session stores `shot_delay_us` = 20000

#### Scenario: Audit and totals
- **WHEN** the delay change moves two shots to other scores
- **THEN** the audit has a rescore entry for each of the two shots, and the session totals use the new scores

#### Scenario: Shots without audio or samples
- **WHEN** a shot has no sound onset, or no stored sample at the new time
- **THEN** the shot keeps its time and position, and the answer lists it as skipped

#### Scenario: Refused requests
- **WHEN** the session is active, or the delay is outside −20 000 to 20 000 µs
- **THEN** the station answers 409 for the active session and 400 for the delay, and changes nothing

#### Scenario: History control
- **WHEN** the owner enters 20000 µs in the History "Shot delay" control and applies it
- **THEN** the History view shows the moved shots and the new scores

### Requirement: FR-PAR-015 PDF report with selectable sections
History SHALL make a PDF session report with selectable sections: general information, all shots on one target, series with shot details, the graphs and the coach notes.

Priority: S (Should) · Milestone: M8 · Ref: 13 §8 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Selected sections
- **WHEN** the user selects "Report (PDF)" in the Export menu, clears "Graphs" and downloads
- **THEN** the PDF has the general information, all shots on one target, the series with shot details and the coach notes, and no graphs

#### Scenario: Numbers from the core
- **WHEN** the report shows totals, series scores, the MPI, the extreme spread, the moving average and the correlation
- **THEN** each value comes from the core (`session_statistics_json`, `group_summary_json`, `correlation_json`) and scores are formatted from tenths

#### Scenario: Long tables
- **WHEN** a series table does not fit on the page
- **THEN** it continues on the next page with its header again, and each page has a footer with the title, the page number and the OOSST version

#### Scenario: Section choice per browser
- **WHEN** the user changes the section choice
- **THEN** the choice is stored in `oosst.v1.view.history.report_sections` for this browser
