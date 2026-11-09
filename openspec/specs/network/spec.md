# Network Specification

## Purpose
Requirements for network. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-NET-002 WebSocket protocol with per-client sequence-numbered channels, replay…
The system SHALL satisfy this requirement: WebSocket protocol with per-client sequence-numbered channels, replay buffers and explicit gaps.

Priority: M (Must) · Milestone: M4 · Ref: 17 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-NET-009 Origin check on WebSocket upgrades and state-changing requests
The system SHALL satisfy this requirement: `Origin` check on WebSocket upgrades and state-changing requests; `Host` header validation (DNS-rebinding protection).

Priority: M (Must) · Milestone: M4 · Ref: 14 §9 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-NET-005 Client–station clock sync (ping/pong)
The system SHALL satisfy this requirement: Client–station clock sync (ping/pong). End-to-end latency reporting (`client.perf`).

Priority: M (Must) · Milestone: M5 · Ref: 17 §3.8 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-NET-008 REST API per 17 §4
The system SHALL satisfy this requirement: REST API per `17` §4.

Priority: M (Must) · Milestone: M4–M8 · Ref: 17 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
