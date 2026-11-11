## MODIFIED Requirements

### Requirement: FR-NET-002 WebSocket protocol with per-client sequence-numbered channels, replay…
The system SHALL satisfy this requirement: WebSocket protocol with per-client sequence-numbered channels, replay buffers and explicit gaps.

Priority: M (Must) · Milestone: M4 · Ref: 17 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Commands over WebSocket
- **WHEN** a client sends cmd session.pause with an id
- **THEN** the station runs the command through the session actor and answers ack with the same id and ok true

#### Scenario: Unknown command
- **WHEN** a client sends cmd with an unknown name
- **THEN** the station answers ack with ok false and error.code unknown_command, and the socket stays open

### Requirement: FR-NET-005 Client–station clock sync (ping/pong)
The system SHALL satisfy this requirement: Client–station clock sync (ping/pong). End-to-end latency reporting (`client.perf`).

Priority: M (Must) · Milestone: M5 · Ref: 17 §3.8 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Station perf channel
- **WHEN** a client subscribes to perf
- **THEN** the station sends one message per second with cap_fps, proc_fps, drops, latency p50 and p95, CPU and tracking quality
