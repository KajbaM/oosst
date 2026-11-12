## ADDED Requirements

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
