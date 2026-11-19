## MODIFIED Requirements

### Requirement: FR-SES-004 End-of-session summary
The system SHALL satisfy this requirement: End-of-session summary. Discard with a 10 s undo toast.

Priority: M (Must) · Milestone: M5 · Ref: 12 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Summary shows metrics and group statistics
- **WHEN** the user ends a session
- **THEN** the summary shows metric averages and group statistics per series and for the session
