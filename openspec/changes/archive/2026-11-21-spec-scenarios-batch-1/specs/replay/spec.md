## MODIFIED Requirements

### Requirement: FR-REP-001 Session selection
The system SHALL satisfy this requirement: Session selection: locked to the running session by default, with a browse switch; otherwise any session.

Priority: M (Must) · Milestone: M5 · Ref: 13 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** no session is running and the user opens History
- **THEN** History opens the most recent saved session, and the user can open any saved session from the list

#### Scenario: Locked to the running session
- **WHEN** a session is running and the user opens Replay
- **THEN** Replay shows the running session, and a Browse switch lets the user pick another session without stopping the running one

#### Scenario: Scope filters
- **WHEN** the user filters by discipline, mode and date range
- **THEN** the session list shows only the matching sessions

### Requirement: FR-REP-002 Shot replay
History and the live target SHALL replay a shot with the ghost of the whole trace and a progressive trace up to the playhead, with a transport (play and pause, one sample back and forward, 100 ms back and forward, jump to the shot), speeds 0.1× to 4×, a loop window around the shot and the trace colour modes.

Priority: M (Must) · Milestone: M5 · Ref: 13 §6.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user replays a shot, selects 0.1×, jumps to the shot and steps one sample forward
- **THEN** the playhead is at the shot time plus one sample interval, the progressive trace ends at the playhead over the ghost, and the loop window (default −3 s … +1.5 s) repeats when loop is on

#### Scenario: Next shot without the list
- **WHEN** the user replays shot 3 of a saved session in History and presses Next shot or the next-shot key
- **THEN** the replay loads the next valid shot, the list selects its row and scrolls it into view

#### Scenario: Previous shot at the start
- **WHEN** the first valid shot is selected
- **THEN** Previous shot is disabled and the key does nothing

#### Scenario: Deleted shots are skipped
- **WHEN** the next shot in time is deleted
- **THEN** Next shot goes to the next valid shot
