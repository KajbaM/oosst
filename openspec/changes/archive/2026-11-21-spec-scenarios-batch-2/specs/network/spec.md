## MODIFIED Requirements

### Requirement: FR-NET-002 WebSocket protocol with per-client sequence-numbered channels, replay…
The station SHALL number the messages of each WebSocket channel with its own sequence, SHALL send each client the same sequence, SHALL replay missed messages from a buffer on resume, and SHALL report each lost range with an explicit `gap` message.

Priority: M (Must) · Milestone: M4 · Ref: 17 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** two clients receive the `aim` channel at different read rates
- **THEN** both clients receive the same aim messages with the same `seq` values 1, 2, 3 and so on, with no `gap` message, and a read of one client does not remove messages for the other

#### Scenario: Resume replays missed messages
- **WHEN** a client reconnects with the epoch and the next `seq` of each channel, and the missed messages are still in the replay buffer
- **THEN** the station sends the missed messages of all channels in the order of the hub, then the new messages, without a gap

#### Scenario: Expired replay gives a gap
- **WHEN** a client resumes from a `seq` that is older than the replay buffer
- **THEN** the station sends `gap` with `from_seq`, `to_seq`, `reason` `expired` and the epoch, then the messages that the buffer still holds

#### Scenario: Other epoch gives a gap
- **WHEN** a client resumes with an epoch of an earlier station run
- **THEN** the station sends `gap` with `reason` `epoch` and does not replay messages

#### Scenario: Slow client
- **WHEN** the send queue of one client is full
- **THEN** the station drops the oldest messages of that client only, sends `gap` with `reason` `slow_client` and the `dropped` count, and counts the drops in the diagnostics

#### Scenario: Reconnect without a missing segment
- **WHEN** a browser client is offline for 5 s and connects again (E2E-03)
- **THEN** the aim sequences that it receives are contiguous, and the client has no gap

#### Scenario: Protocol mismatch
- **WHEN** a client sends `hello` with a protocol other than `oosst.v1`
- **THEN** the station sends `error` with `code` `protocol_mismatch` and closes the socket

#### Scenario: Commands over WebSocket
- **WHEN** a client sends cmd session.pause with an id
- **THEN** the station runs the command through the session actor and answers ack with the same id and ok true

#### Scenario: Unknown command
- **WHEN** a client sends cmd with an unknown name
- **THEN** the station answers ack with ok false and error.code unknown_command, and the socket stays open

### Requirement: FR-NET-009 Origin check on WebSocket upgrades and state-changing requests
The station SHALL refuse with 403 each request whose `Host` header does not name the station, and each WebSocket upgrade or state-changing request whose `Origin` is not the station origin or a configured origin.

Priority: M (Must) · Milestone: M4 · Ref: 14 §9 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a request has `Host` `attacker.example`, or a `POST` or a WebSocket upgrade has `Origin` `http://evil.example`
- **THEN** the station answers 403, counts the request in `rejected_host` or `rejected_origin` of the security diagnostics, and accepts the same requests with a loopback `Host` and the station origin

#### Scenario: Allowed hosts
- **WHEN** a request has `Host` `127.0.0.1`, `localhost` or `[::1]` with the bound port
- **THEN** the station accepts the host, and refuses a loopback host with another port or without a port

#### Scenario: Reads and non-browser clients
- **WHEN** a `GET` request that is not an upgrade has a foreign `Origin`, or a state-changing request has no `Origin`
- **THEN** the station accepts the request

#### Scenario: Configured origins
- **WHEN** `OOSST_ALLOWED_ORIGINS` names an `http` or `https` origin
- **THEN** the station accepts that origin and its host, and ignores an origin with another scheme

### Requirement: FR-NET-005 Client–station clock sync (ping/pong)
The station SHALL answer each `ping` with a `pong` that has the client time and the station receive and send times, and SHALL store the latency report `client.perf` of each client in the diagnostics.

Priority: M (Must) · Milestone: M5 · Ref: 17 §3.8 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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
