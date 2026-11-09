# Nfr Latency Specification

## Purpose
Requirements for nfr latency. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: NFR-LAT-001 Aim sample handed to client sockets
The system SHALL satisfy this requirement: Aim sample handed to client sockets: **p95 ≤ 10 ms after frame arrival** at the host, and **p95 ≤ 25 ms after the mid-exposure capture time** at 100 fps. The optional spike delay adds one frame period.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-LAT-002 Capture → rendered on the local display (measured by the protocol…
The system SHALL satisfy this requirement: Capture → rendered on the **local** display (measured by the protocol clock sync): **p95 ≤ 50 ms**. On a coach device over Wi-Fi: p95 ≤ 120 ms.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-LAT-003 Audio input buffering (device and adapter) ≤ 20 ms
The system SHALL satisfy this requirement: Audio input buffering (device and adapter) ≤ 20 ms.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-LAT-004 Shot time t_shot → shot.created at the clients ≤ 100 ms (≤ 150 ms…
The system SHALL satisfy this requirement: Shot time t_shot → `shot.created` at the clients ≤ 100 ms (≤ 150 ms with motion confirmation G7), including the wait for the bracketing frame (`09` §5.2).

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-LAT-005 Command (for example pause) → state visible on all clients ≤ 150 ms…
The system SHALL satisfy this requirement: Command (for example pause) → state visible on all clients ≤ 150 ms on the LAN.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-LAT-006 Signal cues (voice, beep, light) synchronised across clients within…
The system SHALL satisfy this requirement: Signal cues (voice, beep, light) synchronised across clients within ±20 ms of their scheduled time.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
