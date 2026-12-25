## MODIFIED Requirements

### Requirement: FR-SES-002 Lifecycle CREATED / RUNNING / PAUSED / ENDED / RECOVERED (terminal)
The session engine SHALL allow only the transitions of docs/12 §2 between CREATED, RUNNING, PAUSED, ENDED and RECOVERED. Cancel SHALL be possible only from CREATED. Discard SHALL need a confirmation and SHALL delete the session only after a 10 s undo window.

Priority: M (Must) · Milestone: M4 · Ref: 12 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client sends End or Resume in CREATED, Start or Cancel in RUNNING, or Pause in PAUSED
- **THEN** the engine refuses each command with an invalid-transition error, and Start, Pause, Resume and End in this order give ENDED

#### Scenario: Cancel from CREATED
- **WHEN** the user cancels a session in CREATED
- **THEN** the session status becomes `idle`, the session id is cleared, the stored session is deleted, and Start is refused

#### Scenario: Discard with undo window
- **WHEN** the user discards an ended session without the confirmation, then with the confirmation, then selects Undo before 10 s
- **THEN** the station refuses the first discard, the second gives the status `discarded` with the delete time 10 s later, and Undo gives `ended` again; a discard that is not undone deletes the session after 10 s, and Undo is then refused

#### Scenario: Recovered status
- **WHEN** a paused session is marked recovered after a crash
- **THEN** the status is RECOVERED, and the open pause ends at the time of the mark

#### Scenario: Stop of the station during a pause
- **WHEN** the station stops while a session is paused, and then starts again
- **THEN** the stored session is `recovered`, and its stored pause and phase end at the last stored time of the session

#### Scenario: New session while a session waits for Start
- **WHEN** a match waits for Start, and a client makes a new session
- **THEN** the station deletes the session that did not start, and the new session is the current one
