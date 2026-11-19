# Extensibility Specification

## Purpose
Requirements for extensibility. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-EXT-001 Stream-kind registry including the reserved future kinds, with…
The system SHALL satisfy this requirement: Stream-kind registry including the reserved future kinds, with encode/decode tests.

Priority: M (Must) · Milestone: M1 · Ref: 18 §1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-EXT-002 Source-adapter interface used by all inputs (camera, audio, simulator)
The system SHALL satisfy this requirement: Source-adapter interface used by all inputs (camera, audio, simulator).

Priority: M (Must) · Milestone: M4 · Ref: 18 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: One source adapter interface
- **WHEN** the station lists inputs
- **THEN** the camera, audio and simulator sources each answer discover, status, controls and stream descriptors through the same adapter interface

### Requirement: FR-EXT-003 Analyzer registry
The system SHALL satisfy this requirement: Analyzer registry; all metrics implemented as analyzers.

Priority: M (Must) · Milestone: M1 · Ref: 18 §5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-EXT-005 Reserved protocol channel codes and the sensor.announce message…
The system SHALL satisfy this requirement: Reserved protocol channel codes and the `sensor.announce` message schema (not implemented in v1).

Priority: M (Must) · Milestone: M4 · Ref: 17 §3.5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-EXT-006 Device-manager UI pattern shared by camera, microphone and future…
The system SHALL satisfy this requirement: Device-manager UI pattern shared by camera, microphone and future sensors.

Priority: M (Must) · Milestone: M6 · Ref: 18 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
