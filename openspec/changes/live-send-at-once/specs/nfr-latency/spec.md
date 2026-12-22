## MODIFIED Requirements

### Requirement: NFR-LAT-002 Capture-to-display latency
The p95 time from the capture time of an aim sample to its arrival at the local browser, measured with the ping/pong clock sync, SHALL be at most 50 ms; on a coach device over Wi-Fi at most 120 ms. The browser SHALL report it as `e2e_p95_ms` in `client.perf`.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a browser opens the live view of a simulator station with a camera session, alone on the test machine (`web/e2e/wizard.spec.ts`)
- **THEN** the station diagnostics show the `e2e_p95_ms` of the client, and it is above 0 and at most 50 ms

#### Scenario: Small messages leave the station at once
- **WHEN** a client connects to the station (`crates/oosst-station/src/network.rs`)
- **THEN** the connection has `TCP_NODELAY`, so an `aim` message does not wait until the client confirms the message before it
