## ADDED Requirements

### Requirement: FR-REP-006 Group and statistics tabs, with charts and correlation scatter
History SHALL show, for the shots of the statistics scope, a histogram of the score or of any metric, a correlation scatter of any two metrics with the core regression line, r, p-value and n, the mean score per aiming-time bucket, and the time between shots against the score.

Priority: M (Must) · Milestone: M8 · Ref: 13 §6.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Correlation scatter
- **WHEN** the user opens the Charts panel of a session with 10 valid shots that have metrics
- **THEN** the scatter shows aiming time against score with a regression line, and the caption shows r, p and n = 10 from the core

#### Scenario: Too few shots for a correlation
- **WHEN** the scope has fewer valid shots than `analysis.min_n_correlation`
- **THEN** the scatter shows the points without a regression line, and the caption says that at least that number of shots is needed

#### Scenario: Histogram
- **WHEN** the user selects the histogram of `s1_mm_s`
- **THEN** the chart shows the count of shots per bin from the core, and the bin counts add up to the number of shots with an `s1_mm_s` value

#### Scenario: Score by aiming time
- **WHEN** the aiming times are 3, 3.5, 5 and 9 s with the scores 10.0, 9.0, 10.5 and 8.0 and the bucket is 2 s
- **THEN** the buckets 2–4 s, 4–6 s and 8–10 s have the mean scores 9.5, 10.5 and 8.0

#### Scenario: Interval against score
- **WHEN** the user selects the chart "Time between shots"
- **THEN** the scatter shows `interval_s` on the x axis and the score on the y axis, and the first shot of the session has no point

#### Scenario: Histogram bins from the core
- **WHEN** the values are 1, 2, 2, 3, 9 with 4 bins
- **THEN** the bins are [1, 3), [3, 5), [5, 7), [7, 9] with the counts 3, 1, 0, 1

#### Scenario: Bucket means from the core
- **WHEN** the pairs (3, 100), (3.5, 90), (5, 105), (9, 80) are put in 2 s buckets
- **THEN** the buckets are [2, 4) with n = 2 and mean 95, [4, 6) with n = 1 and mean 105, and [8, 10) with n = 1 and mean 80
