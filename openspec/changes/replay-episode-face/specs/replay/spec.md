## MODIFIED Requirements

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

#### Scenario: Episode after a target swap
- **WHEN** a session has a precision face and then a rapid-fire face with one non-shot episode on each (`crates/oosst-station/src/history/tests_faces.rs`), and the user replays an episode of the second face (`web/e2e/episodeReplay.spec.ts`)
- **THEN** `episode.target_id` names the face of the episode, also for a session that an older station stored without `faces`, and the replay draws this face
