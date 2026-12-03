## MODIFIED Requirements

### Requirement: FR-REP-001 Session selection
Replay SHALL show the running session by default. A Browse switch SHALL let the user open any saved session while the running session continues. With no running session, History SHALL open the most recent saved session. The session list SHALL filter by discipline, mode and date range.

Priority: M (Must) · Milestone: M5 · Ref: 13 §6 · Origin: `docs/archive/04-functional-requirements.md`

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
The shot replay SHALL show the ghost trace and the progressive trace up to the playhead, in the colour modes of the trace. Its transport SHALL step ±1 sample and ±100 ms, jump to the shot, play at 0.1× to 4×, and loop a window around the shot.

In History, Previous shot and Next shot SHALL scroll only the scroll area of the shot list to show the selected row. They SHALL NOT scroll the page.

Priority: M (Must) · Milestone: M5 · Ref: 13 §6.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user replays a shot, selects 0.1×, jumps to the shot and steps one sample forward
- **THEN** the playhead is at the shot time plus one sample interval, the progressive trace ends at the playhead over the ghost, and the loop window (default −3 s … +1.5 s) repeats when loop is on

#### Scenario: Next shot without the list
- **WHEN** the user replays shot 3 of a saved session in History and presses Next shot or the next-shot key
- **THEN** the replay loads the next valid shot, and the list selects its row and scrolls its own area to show the row

#### Scenario: Navigation keeps the page in place
- **WHEN** the replay is in view, the shot list is below it, and the user presses Next shot or Previous shot
- **THEN** the page scroll position does not change

#### Scenario: Row out of the list area
- **WHEN** the next shot's row is below the visible part of the shot list scroll area
- **THEN** the list area scrolls until the row is fully visible in it, and the header row stays visible

#### Scenario: Previous shot at the start
- **WHEN** the first valid shot is selected
- **THEN** Previous shot is disabled and the key does nothing

#### Scenario: Deleted shots are skipped
- **WHEN** the next shot in time is deleted
- **THEN** Next shot goes to the next valid shot

## RENAMED Requirements

- FROM: `### Requirement: FR-REP-003 Synchronised timeline lanes (distance, X/Y, speed, audio) with zoom,…`
- TO: `### Requirement: FR-REP-003 Synchronised timeline lanes`
