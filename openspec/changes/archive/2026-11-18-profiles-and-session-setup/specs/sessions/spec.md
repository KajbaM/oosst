## MODIFIED Requirements

### Requirement: FR-SES-001 Sessions never start automatically
The system SHALL satisfy this requirement: Sessions never start automatically. A New session dialog with presets and overrides.

Priority: M (Must) · Milestone: M5 · Ref: 12 §1, 13 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: New session takes all overrides
- **WHEN** the user starts a session with a shooter, an equipment profile, a discipline, a fire mode and a projectile override
- **THEN** the session row stores each value and the session actor uses them

#### Scenario: Session never starts automatically
- **WHEN** the station starts or a device reconnects
- **THEN** no session is created until the user confirms the New session dialog
