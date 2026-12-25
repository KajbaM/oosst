## ADDED Requirements

### Requirement: NFR-PERF-014 Metric time for long traces and long sessions
The core SHALL compute a metric window from the samples of the window and at most one sample on each side. The core SHALL compute the median sample period of a trace one time for each shot. The session statistics SHALL make the table of the metric rows one time for each call. The extreme spread SHALL compare only the points that can be an end of it.

Priority: S (Should) · Milestone: - · Ref: 11 §1, 19 §2.7

#### Scenario: A window reads only its own samples
- **WHEN** the core computes the window sums, the mean distance and the spread of random windows on random traces with breaks and equal times (`crates/oosst-core/src/metrics/window.rs`)
- **THEN** the values are equal, bit for bit, to the values of a walk over all samples, and the window reads at most two samples more than it contains

#### Scenario: Samples that are not in time order
- **WHEN** the samples of a trace are not in time order
- **THEN** each window reads all samples

#### Scenario: Extreme spread of a large group
- **WHEN** the core selects the points for the extreme spread of random groups and of groups with many equal distances (`crates/oosst-core/src/group.rs`)
- **THEN** the distance is equal, bit for bit, and the pair is the same as in a test of all pairs, and fewer than 100 points of a group of 1000 shots stay for the test

#### Scenario: Benchmark of long inputs
- **WHEN** a developer runs `cargo bench -p oosst-core --bench metrics`
- **THEN** it reports the time of the live metrics and of all metrics for a trace of 60 s at 100 Hz, and the time of the statistics of 1000 shots
