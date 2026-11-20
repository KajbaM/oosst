## ADDED Requirements

### Requirement: FR-MET-005 Series and session aggregates (mean, SD) of every metric
The core SHALL give, for the session, for each series and for each phase, the number of shots, the mean and the sample SD of every finite numeric metric of the shots, and the count of shots per ring. The History statistics SHALL show them.

Priority: M (Must) · Milestone: M8 · Ref: 11 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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

### Requirement: FR-MET-007 Sequence and trend analysis (moving average, first vs second half, by…
The core SHALL give, for the score and for any metric, the values versus the shot number with a trailing moving average (`analysis.moving_average_window`, default 5), the cumulative average, and the first-half and second-half means. The statistics SHALL also split the shots by phase (FR-MET-005).

Priority: S (Should) · Milestone: M8 · Ref: 11 §5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Metric trend
- **WHEN** the metric trend of `s1_mm_s` is computed for the values 10, 12, 14, 16, 18, 20 with a window of 5
- **THEN** the moving averages are 10, 11, 12, 13, 14, 16, the first-half mean is 12 and the second-half mean is 18

#### Scenario: Shots without the metric
- **WHEN** a shot has no value for the metric
- **THEN** the trend leaves out that shot and keeps the shot numbers of the other shots

#### Scenario: Metric versus shot number chart
- **WHEN** the user selects the metric `aiming_time_s` in the trend chart
- **THEN** the chart shows `aiming_time_s` versus the shot number with its moving average and the series boundaries
