# Metrics Specification

## Purpose
Per-shot metrics, group statistics, the metric registry, correlations, brush-window values and statistics per scope. Narrative and formulas: `docs/design/11-metrics-and-analytics.md`.

## Requirements

### Requirement: FR-MET-001 Classic per-shot metrics
The core SHALL compute the classic per-shot metrics (T, 10.0, 10a0, 10.5, S1, S2, DA, L and the others of docs/11 §2) for each shot from its trace, over the control time before the shot.

Priority: M (Must) · Milestone: M1/M8 · Ref: 11 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a shot has a trace that is stationary at the target centre for the whole control time
- **THEN** 10.0 and 10.5 are 100 %, S1 and S2 are 0 mm/s, L is 0 mm, and the values show in the shot table and the last-shot card

#### Scenario: Uncovered time is not outside
- **WHEN** samples are missing in the control window
- **THEN** the percent values use the covered time only, and a coverage below the limit flags the shot as low coverage

#### Scenario: Recoil flag
- **WHEN** a session has a `dry` shot and a `cartridge` shot
- **THEN** the metric row of the `cartridge` shot has the flag `recoil` = true and the row of the `dry` shot has `recoil` = false, live, in a History read and in the recompute job

#### Scenario: A window without samples
- **WHEN** a shot has no samples in the metric window (`fr_met_001_a_window_without_samples_gives_no_value`)
- **THEN** the time shares, the speeds and the trace lengths have no value, `coverage_pct` is 0, and `da_mm` has its value from the shot position

#### Scenario: Long aiming time
- **WHEN** in a live session the aim stays in the aiming zone for 12 s before a shot
- **THEN** `aiming_time_s` of the shot is 12.0 ± 0.1 at the decision and after the follow-through, and equals the value of a read of the stored session

### Requirement: FR-MET-004 Group statistics for any scope
The core SHALL compute the group statistics (MPI, extreme spread, mean radius, R50, SD x and y, minimum enclosing circle) for any scope of valid shots. The UI SHALL NOT make one group of shots on different targets.

Priority: M (Must) · Milestone: M1 · Ref: 11 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a scope has four valid shots at (5, 0), (−5, 0), (0, 5) and (0, −5) mm
- **THEN** the MPI is (0, 0) mm, the extreme spread is 10 mm, the mean radius and the R50 are 5 mm, and the enclosing circle has its centre at (0, 0) mm and a radius of 5 mm

#### Scenario: Trace group values in the UI
- **WHEN** the user opens session statistics
- **THEN** the UI shows the trace group values from the core for the selected scope

#### Scenario: Scope with two targets
- **WHEN** a session with a target swap has 2 shots on the first target and 2 shots on the second target, and the user opens the session statistics (`web/src/GroupStatistics.test.ts`)
- **THEN** the number of shots and the totals use the 4 shots, the group and aim values use only the 2 shots on the second target, and a text names this target

### Requirement: FR-MET-009 Metric registry for the UI
The core SHALL describe each metric in one registry (key, name, short name, unit, decimals, help), and the UI SHALL build its metric columns, selectors and charts from that registry only.

Priority: M (Must) · Milestone: M1 · Ref: 18 §5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the UI reads `metric_definitions_json` from the core
- **THEN** the shot table column picker, the trend metric select and the chart value selects list every registry metric with its name and unit, and a metric added to the registry shows there without a UI code change

#### Scenario: Metric in tenths of a ring
- **WHEN** the metric `shift_best_tenths` of a shot is 103 (`web/src/shotNumbering.test.ts`, `web/src/GroupStatistics.test.ts`)
- **THEN** the page and the report show 10.3 without a unit, and the SD and the range of a metric have the decimals of its mean

#### Scenario: Trend of a metric in tenths of a ring
- **WHEN** the trend value is `shift_best_tenths`, and the values of three shots are 103, 101 and 99 (`web/src/SessionStats.test.tsx`)
- **THEN** the trend chart shows 10.3, 10.1 and 9.9, and its averages use the same scale

#### Scenario: Default shot table columns come from the core
- **WHEN** a browser without a column preference shows the shot table
- **THEN** its columns are `shot_table_columns_json` of the core: `no`, `d`, `r`, `aiming_time_s`, `p10_0`, `p10a0`, `s1_mm_s`, `s2_mm_s` and `da_mm`

### Requirement: FR-MET-003 Extended stability, release and follow-through metrics
The system SHALL compute, for each shot, the hold metrics of docs/11 §3.1 over W[−C, 0] relative to the AAP, and the release metrics of docs/11 §3.2 at the shot time. Each metric SHALL be in the metric registry with its key, name, unit, decimals and help. A metric without enough valid samples SHALL be `null`.

Priority: S (Should) · Milestone: M8 · Ref: 11 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Hold ellipse, spread and sway frequency (MV10)
- **WHEN** the aim moves as x = 3 cos(2π·4·t) mm, y = sin(2π·4·t) mm for 2 s at 100 Hz before the shot, with C = 1000 ms
- **THEN** `hold_mr_mm` = 2.127 ± 0.01, `hold_sd_mm` = 0.690 ± 0.01, `hold_ellipse_area_mm2` = 18.85 ± 0.1, `hold_ellipse_angle_deg` = 90.0 ± 0.5 and `hold_freq_hz` = 4.0 ± 0.1

#### Scenario: Sway frequency with a short control interval
- **WHEN** the MV10 trace is analysed with C = 500 ms
- **THEN** `hold_freq_hz` comes from the zero-crossing estimate and is 4.0 ± 0.5

#### Scenario: Sway frequency with a low frame rate
- **WHEN** the aim sways with 10.5 Hz at 30.3 fps, with 12 Hz at 30 fps, or with 6 Hz or 9 Hz at 25 fps
- **THEN** `hold_freq_hz` is the frequency of the sway ± 0.2 Hz, and it is never above half of the frame rate

#### Scenario: Settling (MV11)
- **WHEN** the aim moves on a circle of radius 2 mm with a period of 1 s from −3000 ms to −1500 ms, then on a circle of radius 1 mm with a period of 1 s up to the shot
- **THEN** `settling` = 2.00 ± 0.02 and `hold_ratio_pct` = 100

#### Scenario: Hold ratio outside the 10.0 radius (MV13)
- **WHEN** the aim moves on a circle of radius 3 mm with a period of 1 s for 2 s before the shot, on the AR target (S10 = 2.5 mm)
- **THEN** `hold_ratio_pct` = 0 and `hold_mr_mm` = 3.00 ± 0.01

#### Scenario: Release at constant speed (MV12)
- **WHEN** the aim follows the MV4 trace: stationary at (−5, 0), then linear motion to (5, 0) over the last 1 s
- **THEN** `rel_v_mm_s` = 10.0 ± 0.2, `rel_a_mm_s2` = 0 ± 1, `rel_dir_deg` = 90.0 ± 0.5, `rel_inward` = 0 and `coord_slope_mm_s` = 10.0 ± 0.2
- **AND** `shift_best_ms` = −480 and `shift_best_tenths` = 109
- **AND** `release_quality` = 64.9 ± 0.5 with the default weights

#### Scenario: Shot between two frames
- **WHEN** the aim follows the MV4 trace with frames at 100 fps, and the shot comes 0.1 ms, 2.5 ms, 5 ms or 9.9 ms after a frame
- **THEN** `rel_v_mm_s` = 10.0 ± 0.2, `rel_a_mm_s2` = 0 ± 1, `rel_dir_deg` = 90.0 ± 0.5 and `release_quality` = 64.9 ± 0.5, as for a shot at the time of a frame

#### Scenario: Time since the last velocity reversal (MV14)
- **WHEN** the aim moves as x = 2 sin(2π·t) mm, y = 0 for 2 s before the shot
- **THEN** `rel_since_reversal_ms` = 250 ± 10

#### Scenario: Stationary hold gives the full release quality
- **WHEN** the aim follows the MV1 trace: stationary at (0, 0) for 2 s
- **THEN** `release_quality` = 100, `rel_v_mm_s` = 0, `hold_sd_mm` = 0 and `hold_ratio_pct` = 100

#### Scenario: Not enough samples
- **WHEN** the control interval has fewer valid samples than a metric needs, for example no sample in W[−3000, −1500] for `settling`
- **THEN** that metric is `null` and the other metrics of the shot keep their values

#### Scenario: New metrics are in the registry
- **WHEN** a client reads the metric definitions
- **THEN** each new key has a name, a unit, a number of decimals, a help text and the analyzer `core.hold` or `core.release`, and none of them is a default visible column

### Requirement: FR-MET-008 Hold metrics for non-shot episodes
The system SHALL compute, for each stored non-shot episode, its duration and the hold metrics of docs/11 §3.1 over its last C ms, its steadiest C ms and its whole duration. C SHALL be the control time of the last recompute of the session, else the schema default. `GET /api/v1/sessions/{id}/episodes` SHALL return these values. History SHALL show the values of the steadiest C ms.

Priority: S (Should) · Milestone: M8 · Ref: 11 §3.4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Last C ms and whole duration (MV15)
- **WHEN** a stored non-shot episode lasts 3 s, with the aim on a circle of radius 2 mm for 2 s and then on a circle of radius 1 mm for 1 s (period 1 s), and C = 1000 ms
- **THEN** the episode has `duration_s` = 3.00, a last-C `hold_mr_mm` of 1.00 ± 0.01 and a whole-duration `hold_mr_mm` of 1.667 ± 0.01

#### Scenario: Hold between the way onto the target and the way off it
- **WHEN** an episode has 1.5 s of movement onto the target, 3 s on a circle of radius 1 mm and 1.5 s of movement off the target, and C = 1000 ms (`crates/oosst-core/src/metrics/tests.rs`)
- **THEN** the steadiest `hold_mr_mm` is 1.00 ± 0.01, and the last-C value is above 20, because it has the movement off the target

#### Scenario: Short episode or missing frames
- **WHEN** an episode is shorter than C, or no window of C has samples for 90 % of its time
- **THEN** `steadiest` is `null`, and History shows "--" for its values

#### Scenario: Very long time without samples
- **WHEN** an imported session has an episode with 31 years between two samples, or an episode that starts 285 years before its first sample
- **THEN** the station gives the metrics at once, the steadiest window is the same as without this time, and `hold_freq_hz` of the whole duration is `null` when its grid has more than 1 000 000 points

#### Scenario: Episodes API
- **WHEN** a client calls `GET /api/v1/sessions/{id}/episodes` for a saved session with a stored non-shot episode
- **THEN** that episode row has `metrics` with `duration_s`, `control_ms`, `last`, `steadiest` and `whole`, and the last three each hold the §3.1 hold metric keys

#### Scenario: Shot episodes and episodes without samples
- **WHEN** an episode belongs to a shot, or the station did not store its samples
- **THEN** its row has `metrics` = `null`

### Requirement: FR-MET-002 Configurable control time and windows
The system SHALL compute shot metrics with the `metrics.*` values of the session settings, and SHALL implement each option of docs/11 §2.1–§2.3. History reads and the recompute job SHALL use the values of the stored session settings, with the control time of the request or of the last recompute.

Priority: M (Must) · Milestone: M8 · Ref: 11 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Aiming zone options (MV16)
- **WHEN** on the AR target the aim is at (500, 0) mm from −12 s, at (60, 0) from −10 s, at (28, 0) from −8 s and at (0, 0) from −6 s to the shot
- **THEN** `aiming_time_s` is 10.00 ± 0.01 with `card`, 8.00 ± 0.01 with `black_x2`, 6.00 ± 0.01 with `scoring_area` and 12.00 ± 0.01 with `episode`

#### Scenario: 10a0 centre options (MV17)
- **WHEN** a session has a sighter at (−10, 0), match shots S1 at (0, 0) and S2 at (2, 0) in series 1, and a match shot S3 at (5, 0) in series 2
- **THEN** the 10a0 centre of S3 is (2.333, 0) ± 0.001 with `mpi_session`, (5, 0) with `mpi_series`, (1, 0) with `mpi_causal` and the AAP of S3 with `aap`
- **AND** the 10a0 centre of the sighter is (−10, 0) with `mpi_session`, because each kind group has its own MPI

#### Scenario: Causal centre of the first shot
- **WHEN** `metrics.ten_a_center` is `mpi_causal` and a shot has no previous shot of its kind group
- **THEN** its 10a0 centre is the target centre (0, 0)

#### Scenario: DA options (MV18)
- **WHEN** the aim is stationary at (1, 0) for 2 s, the shot is at (3, 0) and the session MPI of its kind group is (2, 0)
- **THEN** `da_mm` is 3.00 with `center_to_shot`, 2.00 with `aap_to_shot` and 1.00 with `mpi_to_shot`, and `aap_dev_mm` and `aap_off_mm` do not change with the mode

#### Scenario: S2 window (MV19)
- **WHEN** the aim is stationary at (0, 0) up to −400 ms and then moves along x at 10 mm/s to the shot
- **THEN** `s2_mm_s` is 10.0 ± 0.2 with `metrics.s2_window_ms` = 250 and 8.0 ± 0.2 with `metrics.s2_window_ms` = 500

#### Scenario: Live session uses the session settings
- **WHEN** a session starts with `metrics.s2_window_ms` = 500 and `metrics.da_mode` = `aap_to_shot`, and a shot is recorded
- **THEN** the shot's `s2_mm_s` uses W[−500, 0] and its `da_mm` equals its `aap_dev_mm`

#### Scenario: Stored sessions use their stored settings
- **WHEN** a session saved with `metrics.s2_window_ms` = 500 is read in History or recomputed with `control_time_ms` = 2000
- **THEN** its metrics use W[−500, 0] for S2 and a control interval of 2000 ms

#### Scenario: Live metrics after a placement correction
- **WHEN** a placement correction (FR-CAL-014) moves the shots of a live session, and the actor writes the session
- **THEN** within 2 s the live metric values of each moved shot equal a recompute of the stored session (FR-DATA-007), and the clients get them in `shot.metrics_patch`

#### Scenario: Live metrics of a promoted shot
- **WHEN** a rejected decision before the last shot of a live session is promoted, and the actor writes the session
- **THEN** within 2 s the live metric values of the promoted shot equal a recompute of the stored session

#### Scenario: One rule for the previous shot
- **WHEN** shot 5 of a live session is deleted, then shot 6 is fired, and the actor writes the session
- **THEN** `interval_s` of shot 6 is the time from shot 4 to shot 6, live, in a History read and in the recompute job (the latest counted shot before the shot, docs/11 §2, Q-MET-5)

#### Scenario: Live metrics after a shot edit
- **WHEN** a shot of a live session is deleted, restored, excluded or included after the next shot, and the actor writes the session
- **THEN** within 2 s the live `interval_s` of the next shot equals a recompute of the stored session

#### Scenario: Live trace metrics use the session settings
- **WHEN** the session has `metrics.s2_window_ms` = 500 and the live trace is still at (0, 0) up to −400 ms and then moves along x at 10 mm/s
- **THEN** the S2 value of the live panel is 8.0 ± 0.2 mm/s
- **AND** in a later session with `metrics.s2_window_ms` = 250 it is 10.0 ± 0.2 mm/s

#### Scenario: Settings change in a running session
- **WHEN** `metrics.control_time_ms`, `metrics.s2_window_ms`, `metrics.da_mode` and `trace.trace_gap_ms` change after shot 3 of a session, and three more shots follow
- **THEN** all six shots use the values of the session creation, live and in a History read, and the next session uses the new values

#### Scenario: Interval after a restore and after a new kind
- **WHEN** a session has 6 shots, the user deletes the shots 5 and 4, restores shot 5 and sets the kind of shot 2 to `calibration` (`crates/oosst-station/src/session_actor/tests_live_metrics.rs`)
- **THEN** within 2 s the live `interval_s` of shot 5 is the time from shot 3, and the one of shot 3 is the time from shot 1

### Requirement: FR-MET-006 Correlation analysis between any two metrics
The system SHALL compute, for two lists of paired values, n, the Pearson correlation r, the least-squares slope and intercept, and the two-sided p-value of r (t-test with df = n − 2). The values other than n SHALL be `null` when n is below the minimum n (`analysis.min_n_correlation`, default 5) or when a list has no variance. The UI SHALL read these values from the core through WASM.

Priority: M (Must) · Milestone: M8 · Ref: 11 §5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Reference vector (MV8)
- **WHEN** x = [1, 2, 3, 4, 5] and y = [2, 4, 5, 4, 5] with a minimum n of 5
- **THEN** n = 5, r = 0.7746 ± 0.0001, slope = 0.6, intercept = 2.2 and p = 0.124 ± 0.001

#### Scenario: Too few pairs
- **WHEN** x and y have 4 pairs and the minimum n is 5
- **THEN** n = 4 and r, slope, intercept and p are `null`

#### Scenario: No variance
- **WHEN** every x value is the same
- **THEN** r, slope, intercept and p are `null`

#### Scenario: Equal values with a rounded mean
- **WHEN** every x value or every y value is 0.1 and there are 6 pairs, so the calculated mean is not exactly 0.1
- **THEN** r, slope, intercept and p are `null`

#### Scenario: Pairs with a missing value
- **WHEN** a pair has a `null` or non-finite value in x or y
- **THEN** the pair is not used, and n counts only the complete pairs

#### Scenario: WASM export
- **WHEN** the web client calls `correlation_json` with two JSON arrays and a minimum n
- **THEN** it gets the same values as the core function, as JSON

### Requirement: FR-MET-010 Metrics for a brushed time window in the timeline
For a time window that the user brushes on a lane with the mouse or a finger, the system SHALL show the mean distance from the centre, the share of covered time in the 10.0 zone, the mean speed and the path length, computed by the core with the rules of docs/11 §1. The target SHALL highlight the trace in the window.

Priority: S (Should) · Milestone: M8 · Ref: 13 §6.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Circular hold (MV20)
- **WHEN** the aim follows MV3 (a circle of radius 1 mm, period 1 s) and the window is W[−1000, 0]
- **THEN** the mean distance is 1.00 ± 0.01 mm, the share in 10.0 is 100 %, the path length is 6.27 ± 0.06 mm and the mean speed is 6.27 ± 0.06 mm/s

#### Scenario: Linear motion (MV21)
- **WHEN** the aim moves from (0, 0) to (5, 0) at 10 mm/s and the window is W[−500, 0]
- **THEN** the mean distance is 2.50 ± 0.1 mm, the share in 10.0 is 50 ± 2 %, the path length is 5.0 ± 0.1 mm and the mean speed is 10.0 ± 0.2 mm/s

#### Scenario: Brush in History
- **WHEN** the user drags over a time window on a History lane
- **THEN** the view shows the four window metrics and the window times, and the target draws the trace of that window with a highlight
- **AND WHEN** the user clears the brush
- **THEN** the window metrics and the highlight go away

#### Scenario: Window without samples
- **WHEN** the brushed window has no covered time
- **THEN** each window metric is `null` and the view shows "No samples in the window"

#### Scenario: Smoothing of the session
- **WHEN** the session has another value of `metrics.speed_smoothing_ms` than the default (`fr_met_010_window_metrics_use_the_settings_of_the_session`)
- **THEN** the path length and the mean speed of the window use the value of the session

#### Scenario: Brush with a finger
- **WHEN** the user drags a finger along a lane, clears the brush, and then taps the lane (`web/e2e/timelineLanes.spec.ts`)
- **THEN** the drag shows the window metrics, and the tap moves the replay to its time without a brush

### Requirement: FR-MET-005 Series and session aggregates (mean, SD) of every metric
The core SHALL give, for the session, for each series and for each phase, the number of shots, the mean and the sample SD of every finite numeric metric of the shots, and the count of shots per ring. The History statistics SHALL show them.

Priority: M (Must) · Milestone: M8 · Ref: 11 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Series metric aggregates
- **WHEN** series 1 has shots with `aiming_time_s` 4, 6 and 8, and series 2 has shots with `aiming_time_s` 5 and 7
- **THEN** series 1 has `aiming_time_s` n = 3, mean = 6 and SD = 2, series 2 has n = 2, mean = 6 and SD = 1.414 ± 0.001, and the session has n = 5 and mean = 6

#### Scenario: Averages of directions
- **WHEN** three shots have `dir_deg` 350, 20 and 5 (`crates/oosst-core/src/session_stats.rs`)
- **THEN** the mean is 5, the SD is 15, and the range is 350 to 20: the sector of the values, clockwise; two shots with `rel_dir_deg` 0 and 180 have no mean direction, so the statistics have no value for it

#### Scenario: Direction near 12 o'clock
- **WHEN** the direction of the mean point of impact is 359.7° (`web/src/decimalText.test.ts`)
- **THEN** the statistics show 0°, and not 360°

#### Scenario: Ring counts per series
- **WHEN** series 1 has the scores 10.4, 9.8 and 10.9
- **THEN** its ring counts are 10: 2 and 9: 1

#### Scenario: Phase aggregates
- **WHEN** a session has sighter shots in run 0 and match shots in run 1
- **THEN** the statistics have one entry per run with its shots, total, average, ring counts and metric aggregates

#### Scenario: Series table in History
- **WHEN** the user opens the statistics of a stored session
- **THEN** the series table shows the ring counts and the mean of each visible metric for each series

#### Scenario: Marks of the best and the worst series
- **WHEN** all series have the same total, or only one series is complete and it has the highest total (`web/src/sessionStatistics.test.ts`)
- **THEN** no series has the mark "best" or "worst", because one series cannot be both

#### Scenario: Recoil is not in the averages
- **WHEN** three shots have `ft_speed_mm_s` 2, 90 and 4 and `aiming_time_s` 4, 6 and 8, and the row of the second shot has `recoil` = true
- **THEN** the session has `ft_speed_mm_s` n = 2 and mean = 3, and `aiming_time_s` n = 3 and mean = 6

### Requirement: FR-MET-007 Sequence and trend analysis
The core SHALL give, for the score and for any metric, the values versus the shot number with a trailing moving average (`analysis.moving_average_window`, default 5), the cumulative average, and the first-half and second-half means. The statistics SHALL also split the shots by phase (FR-MET-005).

Priority: S (Should) · Milestone: M8 · Ref: 11 §5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Metric trend
- **WHEN** the metric trend of `s1_mm_s` is computed for the values 10, 12, 14, 16, 18, 20 with a window of 5
- **THEN** the moving averages are 10, 11, 12, 13, 14, 16, the first-half mean is 12 and the second-half mean is 18

#### Scenario: Shots without the metric
- **WHEN** a shot has no value for the metric
- **THEN** the trend leaves out that shot and keeps the shot numbers of the other shots

#### Scenario: Metric versus shot number chart
- **WHEN** the user selects the metric `aiming_time_s` in the trend chart
- **THEN** the chart shows `aiming_time_s` versus the shot number with its moving average and the series boundaries

#### Scenario: Window of the score trend
- **WHEN** the user sets `analysis.moving_average_window` to 3
- **THEN** the trend of the score in the statistics and in the PDF report uses 3 shots, as the trend of a metric does

### Requirement: FR-MET-011 Metric selection presets and reset
The metric selection SHALL have "Reset to default" and the presets Aiming, Shot release and Scoring. The core SHALL define the default selection and each preset set once, from registry keys, and the UI SHALL read them through `oosst-wasm` only.

Priority: S (Should) · Milestone: M9 · Ref: 11 §2.6

#### Scenario: Preset sets come from the core
- **WHEN** the core registry test reads the default selection and the three presets (`crates/oosst-core/src/metrics/registry_tests.rs`)
- **THEN** the default is the registry keys with `default_visible`, each preset key is a registry key, each preset has at least five keys, and `metric_presets_json` gives the same sets

#### Scenario: Apply a preset
- **WHEN** the user selects the preset "Shot release" in "Metrics & graphs" (`web/src/AnalysisOptions.test.tsx`)
- **THEN** the visible metrics are the keys of that preset in registry order, the selected shot metrics and the compare panel change at once, and the graphs and the control window do not change

#### Scenario: Custom selection
- **WHEN** the user applies the preset "Aiming" and then clears one metric
- **THEN** the preset select shows "Custom", and the selection is stored in `oosst.v1.view.analysis.preferences`

#### Scenario: Reset to default
- **WHEN** the user has changed the control window, the metrics, the graphs and the "Raw diagnostic metrics" switch, and selects "Reset to default" (`web/e2e/history.spec.ts`)
- **THEN** each value of the panel is the core default, the preset select shows "Default", and the value stays after a reload
