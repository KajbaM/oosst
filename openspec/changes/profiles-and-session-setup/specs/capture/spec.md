## MODIFIED Requirements

### Requirement: FR-CAP-007 Persist control values in the equipment profile
The system SHALL satisfy this requirement: Persist control values in the equipment profile. Re-apply them in a defined order on every device (re)open.

Priority: M (Must) · Milestone: M6 · Ref: 16 §4.7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Control values are scoped to equipment
- **WHEN** two equipment profiles use the same camera with different exposure values
- **THEN** opening a session with each profile applies that profile exposure value in the defined order
