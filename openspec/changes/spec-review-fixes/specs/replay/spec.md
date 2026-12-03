## MODIFIED Requirements

### Requirement: FR-REP-002 Shot replay
The shot replay SHALL show the ghost trace and the progressive trace up to the playhead, in the colour modes of the trace. Its transport SHALL step ±1 sample and ±100 ms, jump to the shot, play at 0.1× to 4×, and loop a window around the shot.

In History, Previous shot and Next shot SHALL scroll only the scroll area of the shot table to show the selected row. They SHALL NOT scroll the page.

Priority: M (Must) · Milestone: M5 · Ref: 13 §6.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user replays a shot, selects 0.1×, jumps to the shot and steps one sample forward
- **THEN** the playhead is at the shot time plus one sample interval, the progressive trace ends at the playhead over the ghost, and the loop window (default −3 s … +1.5 s) repeats when loop is on

#### Scenario: Next shot without the list
- **WHEN** the user replays shot 3 of a saved session in History and presses Next shot or the next-shot key
- **THEN** the replay loads the next valid shot, and the list selects its row and scrolls its own area to show the row

#### Scenario: Navigation keeps the page in place
- **WHEN** the replay is in view, the shot table is below it, and the user presses Next shot or Previous shot
- **THEN** the page scroll position does not change

#### Scenario: Row out of the list area
- **WHEN** the next shot's row is below the visible part of the shot table scroll area
- **THEN** the list area scrolls until the row is fully visible in it, and the header row stays visible

#### Scenario: Previous shot at the start
- **WHEN** the first valid shot is selected
- **THEN** Previous shot is disabled and the key does nothing

#### Scenario: Deleted shots are skipped
- **WHEN** the next shot in time is deleted
- **THEN** Next shot goes to the next valid shot

### Requirement: FR-REP-004 Overlay comparison of up to 10 shot traces aligned at the shot time
History SHALL overlay the traces of up to 10 shots that the user selects, each in the window from −C to +`metrics.followthrough_ms` around its shot time, either moved so its shot point is at the target centre or in absolute coordinates. Each trace SHALL have its own colour, and a legend SHALL name the shots.

Priority: S (Should) · Milestone: M8 · Ref: 13 §6.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Compare three shots at the shot point
- **WHEN** the user ticks shots 1, 2 and 4 in the History shot table and selects Compare with "At shot point"
- **THEN** the target shows three traces in three colours, each shot point is at the target centre, and the legend lists shots 1, 2 and 4

#### Scenario: Absolute coordinates
- **WHEN** the user selects "Absolute"
- **THEN** each trace keeps its recorded coordinates, and its shot point is at the shot position

#### Scenario: At most 10 shots
- **WHEN** 10 shots are ticked
- **THEN** the other tick boxes are disabled, and the list says that the limit is 10 shots

#### Scenario: Traces route
- **WHEN** a client calls `GET /api/v1/history/sessions/{id}/traces?shots=1,2&before_ms=1000&after_ms=500`
- **THEN** the response has one entry per shot with `number`, `t_us`, `x_mm`, `y_mm` and the `points` in [t_us − 1000 ms, t_us + 500 ms]
- **AND WHEN** a shot number does not exist, or more than 200 shots are requested
- **THEN** the route answers 404 for the unknown shot and 400 for too many shots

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
- **WHEN** the user then selects a shot in the shot table
- **THEN** the target shows that shot, and no episode is selected

#### Scenario: Episode route
- **WHEN** a client calls `GET /api/v1/history/sessions/{id}/episodes/{number}` for a stored non-shot episode
- **THEN** the response has `episode` (the row), `points` (its samples) and `metrics` (FR-MET-008)
- **AND WHEN** the episode does not exist or has no stored samples
- **THEN** the route answers 404
