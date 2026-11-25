## ADDED Requirements

### Requirement: FR-TOOL-005 Latency test mode
The Tools view SHALL have a latency test for the glass-to-glass check of docs/19 §7: a dark disc that jumps between two positions every 500 ms, the steps of the phone-video measurement, and the latencies that the station (capture to sending, p95) and the browser (capture to arrival, p50/p95) measure.

Priority: S (Should) · Milestone: M9 · Ref: 19 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user opens `#tools/latency` and clicks Start, then Stop (`web/e2e/latencyTool.spec.ts`)
- **THEN** the disc moves from left to right and back within 1.5 s each, the jump count stops when the test stops, and the station and browser latencies show in ms or as "--" before a measurement
