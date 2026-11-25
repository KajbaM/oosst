## MODIFIED Requirements

### Requirement: NFR-LAT-004 Shot time t_shot → shot.created at the clients ≤ 100 ms (≤ 150 ms…
The time from the true shot time t_shot to `shot.created` at each client SHALL be at most 100 ms, or 150 ms with the motion confirmation G7, including the wait for the bracketing frame (`09` §5.2). The station SHALL run the shot decisions at least every 5 ms.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a simulated camera session in the dry fire mode (G7 off) runs with two WebSocket clients on loopback, and the test maps the scenario clock to its own clock through `GET /api/v1/simulator` (`crates/oosst-station/tests/latency.rs`)
- **THEN** the first `shot.created` reaches each client at most 100 ms after the true shot time

### Requirement: NFR-LAT-005 Command (for example pause) → state visible on all clients ≤ 150 ms…
A session command SHALL reach every client as the new state within 150 ms on the LAN.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `POST /api/v1/session/action` sends `session.pause` and then `session.resume` while two WebSocket clients listen on loopback (`crates/oosst-station/tests/latency.rs`)
- **THEN** each client gets the `state` message with `paused`, then with `running`, at most 150 ms after the request
