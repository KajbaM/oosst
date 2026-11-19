## MODIFIED Requirements

### Requirement: FR-SHOT-004 Gates G1–G7, configurable per fire mode, with the first failing…
The system SHALL satisfy this requirement: Gates G1–G7, configurable per fire mode, with the first failing reason recorded.

Priority: M (Must) · Milestone: M3/M4 · Ref: 09 §5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Fire mode comes from the session
- **WHEN** the user starts a session with fire mode dry
- **THEN** the session stores fire_mode dry and the gates use the dry-fire switches and fingerprint
