# Simulator Specification

## Purpose
Requirements for simulator. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-SIM-001 Scenario-driven simulator
The system SHALL satisfy this requirement: Scenario-driven simulator: trajectory model, frame and audio synthesis, events and faults.

Priority: M (Must) · Milestone: M4 · Ref: 19 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Simulator supports rotation
- **WHEN** a scenario sets orientation rotate to 90, 180 or 270
- **THEN** the simulator renders rotated frames and does not refuse the scenario

#### Scenario: Simulator draws ring numbers
- **WHEN** the simulator renders a target that has ring numbers
- **THEN** the frames show the ring numbers as the target definition specifies

### Requirement: FR-SIM-002 Ground-truth export for tests
The system SHALL satisfy this requirement: Ground-truth export for tests.

Priority: M (Must) · Milestone: M4 · Ref: 19 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SIM-003 Dev-mode simulator controls in the UI (trigger shot, inject noise,…
The system SHALL satisfy this requirement: Dev-mode simulator controls in the UI (trigger shot, inject noise, disconnect).

Priority: S (Should) · Milestone: M5 · Ref: 17 §3.7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Fault injection controls
- **WHEN** the station runs in simulator mode
- **THEN** the UI offers camera disconnect, microphone disconnect, audio dropout, clock jump, neighbour shot and handling noise, and each control posts the matching simulator event

#### Scenario: Injected sound does not depend on the injection time
- **WHEN** two stations run the same scenario, and each gets the same sequence of injected `neighbour_shot` and `handling_noise` events at different request times
- **THEN** the n-th injected sound has the same samples in both stations, and only its start time differs

#### Scenario: Scenario sounds do not change
- **WHEN** a scenario file has a `neighbour_shot` or `handling_noise` event
- **THEN** the simulator gives the same samples for that sound as before this change

#### Scenario: No controls outside dev mode
- **WHEN** the station runs with native devices, or the client cannot send the `sim.*` commands
- **THEN** the UI shows no simulator fault or noise controls
