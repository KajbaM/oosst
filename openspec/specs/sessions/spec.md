# Sessions Specification

## Purpose
Requirements for sessions. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-SES-001 Sessions never start automatically
The system SHALL satisfy this requirement: Sessions never start automatically. A New session dialog with presets and overrides.

Priority: M (Must) · Milestone: M5 · Ref: 12 §1, 13 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SES-002 Lifecycle CREATED / RUNNING / PAUSED / ENDED / RECOVERED (terminal)
The system SHALL satisfy this requirement: Lifecycle CREATED / RUNNING / PAUSED / ENDED / RECOVERED (terminal). Cancel from CREATED; discard = deferred delete with confirmation and undo.

Priority: M (Must) · Milestone: M4 · Ref: 12 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SES-003 Pause rejects shots (reason paused) and stops the session and phase…
The system SHALL satisfy this requirement: Pause rejects shots (reason `paused`) and stops the session and phase timers.

Priority: M (Must) · Milestone: M4 · Ref: 12 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SES-004 End-of-session summary
The system SHALL satisfy this requirement: End-of-session summary. Discard with a 10 s undo toast.

Priority: M (Must) · Milestone: M5 · Ref: 12 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SES-005 Shot kinds and statuses, the out_of_window flag with the phase policy…
The system SHALL satisfy this requirement: Shot kinds and statuses, the `out_of_window` flag with the phase policy (flag/zero/reject), and the sighter toggle in free training.

Priority: M (Must) · Milestone: M4 · Ref: 12 §1, §3.1, §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SES-006 Undo, restore and delete with audit
The system SHALL satisfy this requirement: Undo, restore and delete with audit. Display renumbering.

Priority: M (Must) · Milestone: M4 · Ref: 12 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SES-007 Series assignment and series totals
The system SHALL satisfy this requirement: Series assignment and series totals.

Priority: M (Must) · Milestone: M1 · Ref: 12 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SES-009 Crash recovery (RECOVERED status, no shot loss)
The system SHALL satisfy this requirement: Crash recovery (RECOVERED status, no shot loss).

Priority: M (Must) · Milestone: M4 · Ref: 14 §10 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SES-010 Session timer showing active time
The system SHALL satisfy this requirement: Session timer showing active time.

Priority: M (Must) · Milestone: M5 · Ref: 12 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
