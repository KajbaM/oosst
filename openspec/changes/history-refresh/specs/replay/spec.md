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

#### Scenario: A read of an open session fails
- **WHEN** History shows a running session and one read of it fails (`web/e2e/episodeReplay.spec.ts`)
- **THEN** History shows the error, reads the session again after 1 s, and then shows the new state without the error

#### Scenario: Link to a shot of an earlier session
- **WHEN** the user opens a shot from the Live view, a newer session ends, and the user opens History again (`web/e2e/live.spec.ts`)
- **THEN** History opens the newer session, and a session of the list opens with its last shot

#### Scenario: Reads of a stored session
- **WHEN** the user opens History with a stored session (`web/src/historyLoads.test.tsx`)
- **THEN** the browser reads the session list, the session and the shot metrics one time each

#### Scenario: Refresh of the open session
- **WHEN** the user refreshes History, and the station answers later (`web/src/historyLoads.test.tsx`)
- **THEN** the session stays on the page until the answer

#### Scenario: One part of a session does not load
- **WHEN** the read of one shot or of the episode list fails (`web/src/historyLoads.test.tsx`)
- **THEN** History shows the error, does not say that the session has no episodes, and removes the error of the shot after another shot loads

#### Scenario: Start of a session that waits
- **WHEN** History shows a session with the state "created", the session starts on another device, and the library has the start 1 s later (`web/src/historyLoads.test.tsx`)
- **THEN** History shows the running session with its shots

#### Scenario: Refresh of all parts
- **WHEN** the user refreshes History with all traces shown (`web/src/historyLoads.test.tsx`)
- **THEN** the browser reads the session, the metrics, the selected shot, the traces and the episodes again; a recalibration and a new shot delay do the same

#### Scenario: Import from the Progress tab
- **WHEN** the user imports a session file while the Progress tab is open (`web/src/historyLoads.test.tsx`)
- **THEN** History opens the Sessions tab with the imported session
