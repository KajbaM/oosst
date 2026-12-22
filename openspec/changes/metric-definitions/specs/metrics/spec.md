## MODIFIED Requirements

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

### Requirement: FR-MET-005 Series and session aggregates (mean, SD) of every metric
The core SHALL give, for the session, for each series and for each phase, the number of shots, the mean and the sample SD of every finite numeric metric of the shots, and the count of shots per ring. The History statistics SHALL show them.

Priority: M (Must) · Milestone: M8 · Ref: 11 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Series metric aggregates
- **WHEN** series 1 has shots with `aiming_time_s` 4, 6 and 8, and series 2 has shots with `aiming_time_s` 5 and 7
- **THEN** series 1 has `aiming_time_s` n = 3, mean = 6 and SD = 2, series 2 has n = 2, mean = 6 and SD = 1.414 ± 0.001, and the session has n = 5 and mean = 6

#### Scenario: Ring counts per series
- **WHEN** series 1 has the scores 10.4, 9.8 and 10.9
- **THEN** its ring counts are 10: 2 and 9: 1

#### Scenario: Phase aggregates
- **WHEN** a session has sighter shots in run 0 and match shots in run 1
- **THEN** the statistics have one entry per run with its shots, total, average, ring counts and metric aggregates

#### Scenario: Series table in History
- **WHEN** the user opens the statistics of a stored session
- **THEN** the series table shows the ring counts and the mean of each visible metric for each series

#### Scenario: Recoil is not in the averages
- **WHEN** three shots have `ft_speed_mm_s` 2, 90 and 4 and `aiming_time_s` 4, 6 and 8, and the row of the second shot has `recoil` = true
- **THEN** the session has `ft_speed_mm_s` n = 2 and mean = 3, and `aiming_time_s` n = 3 and mean = 6

### Requirement: FR-MET-009 Metric registry for the UI
The core SHALL describe each metric in one registry (key, name, short name, unit, decimals, help), and the UI SHALL build its metric columns, selectors and charts from that registry only.

Priority: M (Must) · Milestone: M1 · Ref: 18 §5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the UI reads `metric_definitions_json` from the core
- **THEN** the shot table column picker, the trend metric select and the chart value selects list every registry metric with its name and unit, and a metric added to the registry shows there without a UI code change

#### Scenario: Default shot table columns come from the core
- **WHEN** a browser without a column preference shows the shot table
- **THEN** its columns are `shot_table_columns_json` of the core: `no`, `d`, `r`, `aiming_time_s`, `p10_0`, `p10a0`, `s1_mm_s`, `s2_mm_s` and `da_mm`
