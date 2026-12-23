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

### Requirement: FR-REP-005 Non-shot episode list and replay
History SHALL list the stored non-shot episodes of a session with their start time, duration and last-C hold metrics, and SHALL replay a selected episode on the target with the shot replay transport, without a shot.

Priority: S (Should) · Milestone: M8 · Ref: 13 §6.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Episode list
- **WHEN** a saved session has two stored non-shot episodes and one shot episode
- **THEN** the History Episodes panel lists the two non-shot episodes with their start time, their duration and their hold radius, hold ratio and sway frequency

#### Scenario: No episodes
- **WHEN** a session has no stored non-shot episode
- **THEN** the panel says that the session has no non-shot episodes

#### Scenario: Replay an episode
- **WHEN** the user selects "Replay episode 2"
- **THEN** the target shows the trace of episode 2 without a shot marker, and Play, step and seek work as for a shot

#### Scenario: Back to a shot
- **WHEN** the user then selects a shot in the shot table, "Shot group", or the previous or next shot
- **THEN** the target shows that shot or the group, and no episode is selected

#### Scenario: Episode route
- **WHEN** a client calls `GET /api/v1/history/sessions/{id}/episodes/{number}` for a stored non-shot episode
- **THEN** the response has `episode` (the row), `points` (its samples) and `metrics` (FR-MET-008)
- **AND WHEN** the episode does not exist or has no stored samples
- **THEN** the route answers 404
