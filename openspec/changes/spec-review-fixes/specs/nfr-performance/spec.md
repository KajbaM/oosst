## MODIFIED Requirements

### Requirement: NFR-PERF-007 Open a 90-minute session in History (summary, shots, first trace) ≤ 2 s
The station SHALL answer the reads that open a 90-minute session in History (session detail, shot rows with metrics, first shot with its trace) in 2 s or less in total.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the library holds a session with 90 minutes of 100 Hz samples and 60 shots, one per 90 s episode (`crates/oosst-station/src/history/tests.rs`)
- **THEN** the session detail with 60 shots, the 60 shot rows with metrics, and the first shot with more than 6000 trace points take 2 s or less together

## RENAMED Requirements

- FROM: `### Requirement: NFR-PERF-007 Open a 90-minute session in Replay (summary, shots, first trace) ≤ 2 s`
- TO: `### Requirement: NFR-PERF-007 Open a 90-minute session in History (summary, shots, first trace) ≤ 2 s`
