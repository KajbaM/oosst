## MODIFIED Requirements

### Requirement: NFR-LAT-001 Aim sample handed to client sockets
The station SHALL hand each aim sample to the client sockets with a p95 latency ≤ 10 ms after the frame arrival and ≤ 25 ms after the mid-exposure time at 100 fps. The spike look-ahead MAY add one frame period. Camera samples SHALL reach the session actor at least every 5 ms.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the release soak (`crates/oosst-station/tests/soak.rs`) runs a simulated camera session at 250 fps with two clients and reads `aim_latency_ms` from the diagnostics every 30 s
- **THEN** the largest p95 is above 0 ms and at most 29 ms (25 ms plus one frame period of 4 ms)
