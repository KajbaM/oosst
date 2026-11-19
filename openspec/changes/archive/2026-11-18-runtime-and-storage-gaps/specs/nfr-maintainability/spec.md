## MODIFIED Requirements

### Requirement: NFR-MAIN-003 Defaults defined once (settings schema)
The system SHALL satisfy this requirement: Defaults defined once (settings schema). No duplicated constants in UI code.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Defaults defined once
- **WHEN** the display, analysis or camera settings need a default value
- **THEN** the value comes from the core settings schema, and no other struct defines the same default
