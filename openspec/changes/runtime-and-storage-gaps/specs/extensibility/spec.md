## MODIFIED Requirements

### Requirement: FR-EXT-002 Source-adapter interface used by all inputs (camera, audio, simulator)
The system SHALL satisfy this requirement: Source-adapter interface used by all inputs (camera, audio, simulator).

Priority: M (Must) · Milestone: M4 · Ref: 18 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: One source adapter interface
- **WHEN** the station lists inputs
- **THEN** the camera, audio and simulator sources each answer discover, status, controls and stream descriptors through the same adapter interface
