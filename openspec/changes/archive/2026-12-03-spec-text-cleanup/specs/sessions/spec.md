## MODIFIED Requirements

### Requirement: FR-SES-008 Session title, notes, tags and conditions
A session SHALL have a title, notes, tags and conditions. The user SHALL enter them in the New session dialog, and SHALL change them during the session and after its end. The station SHALL refuse a value outside the limits of docs/16 §4.3, for example an empty tag or a tag of more than 40 characters.

Priority: M (Must) · Milestone: M7 · Ref: 16 §4.3 · Origin: `docs/archive/04-functional-requirements.md`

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
The user SHALL change the kind of a shot during a session and in a saved session. The station SHALL then renumber the shots and update the totals in one transaction, and SHALL write an audit entry.

Priority: S (Should) · Milestone: M7 · Ref: 12 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Sighter to match during a session
- **WHEN** the user changes a sighter to a match shot in the shot detail drawer
- **THEN** the station runs `shot.set_kind`, the engine renumbers the shots and changes the totals, and the audit log has a `change_kind` entry

#### Scenario: Kind change in a stored session
- **WHEN** the user changes the kind of a shot of an ended session in History
- **THEN** the station changes the stored shot, the numbers and the summary in one transaction, with an audit entry

## RENAMED Requirements

- FROM: `### Requirement: FR-SES-003 Pause rejects shots (reason paused) and stops the session and phase…`
- TO: `### Requirement: FR-SES-003 Pause with shot rejection and a timer stop`

- FROM: `### Requirement: FR-SES-005 Shot kinds and statuses, the out_of_window flag with the phase policy…`
- TO: `### Requirement: FR-SES-005 Shot kinds, statuses and the out-of-window flag`
