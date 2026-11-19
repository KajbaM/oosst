## MODIFIED Requirements

### Requirement: FR-REP-001 Session selection
The system SHALL satisfy this requirement: Session selection: locked to the running session by default, with a browse switch; otherwise any session.

Priority: M (Must) · Milestone: M5 · Ref: 13 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Locked to the running session
- **WHEN** a session is running and the user opens Replay
- **THEN** Replay shows the running session, and a Browse switch lets the user pick another session without stopping the running one

#### Scenario: Scope filters
- **WHEN** the user filters by discipline, mode and date range
- **THEN** the session list shows only the matching sessions
