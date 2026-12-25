## MODIFIED Requirements

### Requirement: FR-COACH-005 Notes and quick tags on shots or times
A client SHALL add a note or a quick tag to a shot or to a session time, and SHALL edit and delete it. The station SHALL store each annotation with its author role and client name, and SHALL send each change to every client on the `notes` channel. The quick tags SHALL come from `coach.quick_tags`.

Priority: M (Must) · Milestone: M7 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Quick tag on the selected shot
- **WHEN** the user selects shot 7 and presses the quick tag "flinch"
- **THEN** the station stores an annotation with the shot id, the text "flinch", the author role and the client name, and every client gets it on the `notes` channel

#### Scenario: Note at the current time
- **WHEN** no shot is selected and the user saves a free-text note
- **THEN** the annotation has the current session time `t_us` and no shot id

#### Scenario: Edit and delete
- **WHEN** the user edits or deletes an annotation
- **THEN** the station changes or removes the stored row, and every client gets the change on the `notes` channel

#### Scenario: Quick tags come from the settings schema
- **WHEN** the station has no changed value for `coach.quick_tags`
- **THEN** the panel shows "flinch", "good follow-through", "late", "breathing" and "trigger"

#### Scenario: Notes of the former session
- **WHEN** the session changes from a session with the note "flinch" to a session without notes (`web/src/viewLoads.test.tsx`)
- **THEN** no render of the new session shows the note "flinch"
