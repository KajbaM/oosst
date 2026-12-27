## MODIFIED Requirements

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
