## MODIFIED Requirements

### Requirement: FR-NET-005 Client–station clock sync (ping/pong)
The station SHALL answer each `ping` with a `pong` that has the client time and the station receive and send times, and SHALL store the latency report `client.perf` of each client in the diagnostics.

Priority: M (Must) · Milestone: M5 · Ref: 17 §3.8 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client sends `ping` with an id and `t0`
- **THEN** the station answers `pong` with the same id and `t0`, the station times `t1` and `t2` with `t1` not later than `t2`, and `session_offset_us`

#### Scenario: Client clock offset and latency report
- **WHEN** the client receives pongs and aim messages
- **THEN** the client estimates the clock offset from the pong with the smallest round-trip time, and sends `client.perf` each second with `aim_received`, and with `e2e_p50_ms`, `e2e_p95_ms` and `rtt_ms` when it has these values

#### Scenario: Station stores the client report
- **WHEN** a client sends `client.perf`
- **THEN** the station shows the known fields of the report for that client in `GET /api/v1/diagnostics`, ignores unknown fields, and answers a field with a wrong type with `invalid_args`

#### Scenario: Station perf channel
- **WHEN** a client subscribes to perf
- **THEN** the station sends one message per second with cap_fps, proc_fps, drops, latency p50 and p95, CPU and tracking quality

#### Scenario: Page without a live trace
- **WHEN** no aim sample arrives for one second (`web/src/streamWake.test.ts`)
- **THEN** the client asks the browser for no frame callback, and `client.perf` has no `render_fps` until the next aim sample
