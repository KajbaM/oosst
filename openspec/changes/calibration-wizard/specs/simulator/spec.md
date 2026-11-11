## MODIFIED Requirements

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
