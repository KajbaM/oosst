## MODIFIED Requirements

### Requirement: FR-SIM-003 Dev-mode simulator controls in the UI (trigger shot, inject noise,…
The system SHALL satisfy this requirement: Dev-mode simulator controls in the UI (trigger shot, inject noise, disconnect).

Priority: S (Should) · Milestone: M5 · Ref: 17 §3.7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Fault injection controls
- **WHEN** the station runs in simulator mode
- **THEN** the UI offers camera disconnect, microphone disconnect, audio dropout, clock jump, neighbour shot and handling noise, and each control posts the matching simulator event

#### Scenario: No controls outside dev mode
- **WHEN** the station runs with native devices, or the client cannot send the `sim.*` commands
- **THEN** the UI shows no simulator fault or noise controls
