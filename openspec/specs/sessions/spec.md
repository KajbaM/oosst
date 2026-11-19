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

#### Scenario: New session takes all overrides
- **WHEN** the user starts a session with a shooter, an equipment profile, a discipline, a fire mode and a projectile override
- **THEN** the session row stores each value and the session actor uses them

#### Scenario: Session never starts automatically
- **WHEN** the station starts or a device reconnects
- **THEN** no session is created until the user confirms the New session dialog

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

#### Scenario: Summary shows metrics and group statistics
- **WHEN** the user ends a session
- **THEN** the summary shows metric averages and group statistics per series and for the session

### Requirement: FR-SES-005 Shot kinds and statuses, the out_of_window flag with the phase policy…
The system SHALL satisfy this requirement: Shot kinds and statuses, the `out_of_window` flag with the phase policy (flag/zero/reject), and the sighter toggle in free training.

Priority: M (Must) · Milestone: M4 · Ref: 12 §1, §3.1, §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Excluded status is produced
- **WHEN** the user excludes a shot from statistics
- **THEN** the shot gets status excluded, it does not count in totals or statistics, it stays visible in the shot list, the user can include it again, and each change writes an audit entry

### Requirement: FR-SES-006 Undo, restore and delete with audit
The system SHALL satisfy this requirement: Undo, restore and delete with audit. Display renumbering.

Priority: M (Must) · Milestone: M4 · Ref: 12 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Undo renumbers the next shot
- **WHEN** a session has practice shots 1, 2 and 3, the user presses Undo, and the shooter fires one more shot
- **THEN** every view shows the new shot as number 3, and no view shows the number 4

#### Scenario: Delete renumbers the later shots
- **WHEN** the user deletes shot 2 of shots 1 to 4
- **THEN** the shot table, the last-shot card and the History table show the remaining shots as 1, 2 and 3, and the deleted row shows no number

#### Scenario: Restore puts the number back
- **WHEN** the user restores the deleted shot
- **THEN** every view shows the original numbers 1 to 4 again

#### Scenario: Button names use the shown number
- **WHEN** a screen reader reads the Replay, Delete or Restore button of a shot row
- **THEN** the button name contains the number that the row shows, and the button name of a deleted row identifies the shot without a display number

### Requirement: FR-SES-007 Series assignment and series totals
The system SHALL satisfy this requirement: Series assignment and series totals.

Priority: M (Must) · Milestone: M1 · Ref: 12 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Series follow the session actor
- **WHEN** the user deletes a shot in the first series of 10 shots
- **THEN** the series strip, the series total, the Composite series filter and the session statistics use the core series_index, so the first series contains the next valid shot

#### Scenario: Older sessions without series data
- **WHEN** the session statistics get shots without series_index
- **THEN** the statistics group the shots by the configured series size, as before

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

### Requirement: FR-SES-008 Session title, notes, tags and conditions
The system SHALL satisfy this requirement: Session title, notes, tags and conditions.

Priority: M (Must) · Milestone: M7 · Ref: 16 §4.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Metadata at session start
- **WHEN** the user enters a title, notes, tags and conditions in the New session dialog and starts the session
- **THEN** the session row stores them in `title`, `notes`, `tags_json` and `conditions_json`

#### Scenario: Change during a session
- **WHEN** a client runs `session.update` with new notes and tags during a session
- **THEN** the session actor changes the snapshot, the station stores the values, and every client gets the new `state`

#### Scenario: Change a stored session
- **WHEN** a client sends `PATCH /api/v1/sessions/{id}` with a title and conditions for an ended session
- **THEN** the station stores the values, and History shows them and finds the session by a tag

#### Scenario: Validation
- **WHEN** a client sends a tag that is empty or longer than 40 characters, or notes longer than 2000 characters
- **THEN** the station refuses the change with 400 `invalid_args` and `details.field`

### Requirement: FR-SES-011 Change a shot's kind after the fact (audit)
The system SHALL satisfy this requirement: Change a shot's kind after the fact (audit).

Priority: S (Should) · Milestone: M7 · Ref: 12 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Sighter to match during a session
- **WHEN** the user changes a sighter to a match shot in the shot detail drawer
- **THEN** the station runs `shot.set_kind`, the engine renumbers the shots and changes the totals, and the audit log has a `change_kind` entry

#### Scenario: Kind change in a stored session
- **WHEN** the user changes the kind of a shot of an ended session in History
- **THEN** the station changes the stored shot, the numbers and the summary in one transaction, with an audit entry
