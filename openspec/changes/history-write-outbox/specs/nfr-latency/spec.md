## MODIFIED Requirements

### Requirement: NFR-LAT-001 Aim sample handed to client sockets
The station SHALL hand each aim sample to the client sockets with a p95 latency ≤ 10 ms after the frame arrival and ≤ 25 ms after the mid-exposure time at 100 fps. The spike look-ahead MAY add one frame period. The station SHALL give each camera sample to the session actor when the vision thread releases it. The sample SHALL NOT wait for a periodic tick.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the release soak (`crates/oosst-station/tests/soak.rs`) runs a simulated camera session at 250 fps with two clients and reads `aim_latency_ms` from the diagnostics every 30 s
- **THEN** the largest p95 is above 0 ms and at most 29 ms (25 ms plus one frame period of 4 ms)

#### Scenario: The input loop request does not grow with the session
- **WHEN** the ignored actor load test `nfr_rel_002_actor_load_at_900_shots` runs in release mode a recording camera session up to 900 shots
- **THEN** the actor answers the session request of the input loop (`input_view`) at 900 shots in at most 0.01 ms (p50), and the input view has the same values as the session snapshot

#### Scenario: The aim latency stages add up to the aim latency
- **WHEN** the session actor sends the `aim` message of a camera sample that has the end instant of its tracker call
- **THEN** `GET /api/v1/diagnostics` shows `session.aim_latency_stages_ms` with `frame_to_vision`, `vision_to_actor` and `in_actor`, and for each sample the three stages add up to its aim latency

#### Scenario: A slow commit does not delay the aim samples
- **WHEN** a simulated camera session runs at 100 fps with a WebSocket client, and another connection holds the write lock of the library for 2 s, one time during aiming and one time across a shot
- **THEN** the client receives aim messages during the 2 s, each `session.aim_latency_ms` p95 in the 5 s after the lock is at most 35 ms, `camera.performance.forward_overruns` is 0, and the client receives `shot.created` only after the end of the lock

#### Scenario: A sample does not wait for the input tick
- **WHEN** a simulated camera session runs at 97 fps, so that the phase between the frames and the 5 ms input tick takes each value (`crates/oosst-station/tests/latency.rs`)
- **THEN** the smallest p50 of `vision_to_actor` in ten readings is at most 1 ms
