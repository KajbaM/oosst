## MODIFIED Requirements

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
