## ADDED Requirements

### Requirement: FR-MET-002 Configurable control time and windows
The system SHALL compute shot metrics with the `metrics.*` values of the session settings, and SHALL implement each option of docs/11 §2.1–§2.3. History reads and the recompute job SHALL use the values of the stored session settings, with the control time of the request or of the last recompute.

Priority: M (Must) · Milestone: M8 · Ref: 11 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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

### Requirement: FR-MET-006 Correlation analysis between any two metrics
The system SHALL compute, for two lists of paired values, n, the Pearson correlation r, the least-squares slope and intercept, and the two-sided p-value of r (t-test with df = n − 2). The values other than n SHALL be `null` when n is below the minimum n (`analysis.min_n_correlation`, default 5) or when a list has no variance. The UI SHALL read these values from the core through WASM.

Priority: M (Must) · Milestone: M8 · Ref: 11 §5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Reference vector (MV8)
- **WHEN** x = [1, 2, 3, 4, 5] and y = [2, 4, 5, 4, 5] with a minimum n of 5
- **THEN** n = 5, r = 0.7746 ± 0.0001, slope = 0.6, intercept = 2.2 and p = 0.124 ± 0.001

#### Scenario: Too few pairs
- **WHEN** x and y have 4 pairs and the minimum n is 5
- **THEN** n = 4 and r, slope, intercept and p are `null`

#### Scenario: No variance
- **WHEN** every x value is the same
- **THEN** r, slope, intercept and p are `null`

#### Scenario: Pairs with a missing value
- **WHEN** a pair has a `null` or non-finite value in x or y
- **THEN** the pair is not used, and n counts only the complete pairs

#### Scenario: WASM export
- **WHEN** the web client calls `correlation_json` with two JSON arrays and a minimum n
- **THEN** it gets the same values as the core function, as JSON
