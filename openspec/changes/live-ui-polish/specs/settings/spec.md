## MODIFIED Requirements

### Requirement: FR-SET-001 Settings UI validated by the served JSON Schema
The system SHALL satisfy this requirement: Settings UI validated by the served JSON Schema. Every key wired (coverage test).

Priority: M (Must) · Milestone: M5–M9 · Ref: 14 §6, 19 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Every setting is wired
- **WHEN** the settings coverage test runs
- **THEN** each key in the served settings schema has a UI control or a documented exemption, and the test fails for a key with neither
