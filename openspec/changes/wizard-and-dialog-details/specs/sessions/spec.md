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

#### Scenario: Next session starts with empty metadata
- **WHEN** the user made a session with notes, tags and conditions, and opens the New session dialog again (`web/e2e/sessionMeta.spec.ts`)
- **THEN** the notes, the tags and the conditions are empty
