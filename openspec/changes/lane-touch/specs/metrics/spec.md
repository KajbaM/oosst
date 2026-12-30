## MODIFIED Requirements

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
