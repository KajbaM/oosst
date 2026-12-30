## ADDED Requirements

### Requirement: NFR-REL-021 A defect does not leave a station without its input
After an internal error in a background task, the station SHALL start the task again within 2 s, SHALL count the restart in the diagnostics, SHALL write it to the log and SHALL show a message on the page. After an internal error in the session actor, the station SHALL stop with an error and an exit code that is not 0.

Priority: M (Must) · Milestone: M9 · Ref: 14 §10

#### Scenario: A task has a defect
- **WHEN** a background task panics two times (`crates/oosst-station/src/task_guard.rs`)
- **THEN** the third run goes on, the counter has the value 2, and each restart sends an `error` message with the name of the task

#### Scenario: The input loop ends
- **WHEN** the input loop ends while the session actor runs
- **THEN** it starts again, and it does not start again after the end of the session actor

#### Scenario: The live stream has a defect
- **WHEN** the task of the live stream stops and a shot comes before the next run
- **THEN** the pages receive the shot after the restart

#### Scenario: The session actor has a defect
- **WHEN** the session actor panics
- **THEN** the station stops with an error that tells the user to start OOSST again
