## ADDED Requirements

### Requirement: NFR-PERF-017 Reads of the samples of a long session
A read of the stored samples of many shots or episodes of one session SHALL read the times of the sample chunks one time. For each shot or episode, it SHALL then read only the chunks from the first to the last one that overlap its time range. A range SHALL have all its samples for each length and each order of the chunks.

Priority: S (Should) · Milestone: - · Ref: 16 §5.1

#### Scenario: Work of a long session
- **WHEN** the station reads the metrics of all shots, recomputes the session or changes its shot delay, for a session with 20 shots and one with 80 shots, with samples from the start to the end (`crates/oosst-station/src/history/tests_samples.rs`)
- **THEN** the longer session needs at most 5 times the operations of the SQLite machine

#### Scenario: Equal samples
- **WHEN** the station recorded a session with a pause, trace breaks and camera frames with a wrong time stamp, with the default and the largest `storage.chunk_target_ms`
- **THEN** each range that starts or ends at a limit of a chunk, 1 µs before it or 1 µs after it has the samples of the complete stream in its time, in the same order

#### Scenario: Imported session with a long chunk
- **WHEN** an imported session has a chunk that is longer than `storage.chunk_target_ms` permits, and chunk numbers that do not follow the time
- **THEN** each range has the samples of the complete stream in its time
