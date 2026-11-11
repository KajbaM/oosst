## MODIFIED Requirements

### Requirement: FR-SCO-006 Projectile-diameter override per discipline or equipment (for example…
The system SHALL satisfy this requirement: Projectile-diameter override per discipline or equipment (for example centre fire).

Priority: M (Must) · Milestone: M1 · Ref: 07 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Discipline projectile is used
- **WHEN** a session uses a discipline with a projectile diameter and no override
- **THEN** shots are scored with the discipline projectile diameter

#### Scenario: Override order
- **WHEN** a session override and an equipment override both exist
- **THEN** the session override wins over the equipment override, and the equipment override wins over the discipline value
