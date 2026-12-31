# NFR Latency Specification

## Purpose
Latency limits from capture and from the shot to the clients, for commands and for signal cues. Narrative: `docs/design/14-system-architecture.md` §3–§4 and `docs/design/17-api-and-protocol.md` §6.

## Requirements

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

### Requirement: NFR-LAT-002 Capture-to-display latency
The p95 time from the capture time of an aim sample to its arrival at the local browser, measured with the ping/pong clock sync, SHALL be at most 50 ms; on a coach device over Wi-Fi at most 120 ms. The browser SHALL report it as `e2e_p95_ms` in `client.perf`.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a browser opens the live view of a simulator station with a camera session, alone on the test machine (`web/e2e/wizard.spec.ts`)
- **THEN** the station diagnostics show the `e2e_p95_ms` of the client, and it is above 0 and at most 50 ms

#### Scenario: Small messages leave the station at once
- **WHEN** a client connects to the station (`crates/oosst-station/src/network.rs`)
- **THEN** the connection has `TCP_NODELAY`, so an `aim` message does not wait until the client confirms the message before it

#### Scenario: Preview on a slow network
- **WHEN** a client of a Linux station opens the camera preview and does not read it for 3 s (`crates/oosst-station/tests/preview_limits.rs`)
- **THEN** at most 8 pictures wait for the client, the station leaves out the others and counts them, so the client then gets a new picture and not pictures that are seconds old

### Requirement: NFR-LAT-003 Audio input buffering (device and adapter) ≤ 20 ms
The station SHALL request an audio input buffer of at most 20 ms (device periods) and SHALL add no buffer in the adapter: each period goes to the worker queue in the device callback. The audio status SHALL report the requested buffer.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station opens the native audio input (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** it requests 3 periods of 256 frames at 48 kHz, which is 16 000 µs, and `requested_buffer_us` in the audio status is 16 000

### Requirement: NFR-LAT-004 Shot-to-client latency
The time from the true shot time t_shot to `shot.created` at each client SHALL be at most 100 ms, or 150 ms with the motion confirmation G7, including the wait for the bracketing frame (`09` §5.2). The station SHALL run the shot decisions at least every 5 ms.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a simulated camera session in the dry fire mode (G7 off) runs with two WebSocket clients on loopback, and the test maps the scenario clock to its own clock through `GET /api/v1/simulator` (`crates/oosst-station/tests/latency.rs`)
- **THEN** the first `shot.created` reaches each client at most 100 ms after the true shot time

### Requirement: NFR-LAT-005 Command-to-client latency
A session command SHALL reach every client as the new state within 150 ms on the LAN.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `POST /api/v1/session/action` sends `session.pause` and then `session.resume` while two WebSocket clients listen on loopback (`crates/oosst-station/tests/latency.rs`)
- **THEN** each client gets the `state` message with `paused`, then with `running`, at most 150 ms after the request

### Requirement: NFR-LAT-006 Signal cue synchronisation across clients
Each client SHALL schedule a `signal.cue` at its session time on its own clock with the ping/pong clock offset. The scheduled start of a beep and of a light frame SHALL agree across clients within ±20 ms. Voice cues have a lower accuracy, because the start delay of speech synthesis is not under client control (ADR-015).

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** two browser clients show the live view while a session with a preset of short cues runs (`web/e2e/modes.spec.ts`)
- **THEN** both clients schedule the `green`, `short` and `red` cues, and for each cue the scheduled station times differ by at most 20 000 µs and the wall-clock times by at most 20 ms

#### Scenario: Cue time from the clock offset
- **WHEN** the client has a clock sample with an offset of 1 000 000 µs and a session offset of 500 000 µs, and a beep cue at 2 000 000 µs arrives
- **THEN** the client schedules the beep at client time 1500 ms, and a second copy of the cue is not scheduled again

#### Scenario: Clock change before the cue
- **WHEN** a new clock sample moves the cue time by 2 ms or less, or by more than 2 ms before the cue time
- **THEN** the client keeps the schedule for the small change, and cancels and schedules the cue again for the large change
