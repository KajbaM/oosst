## ADDED Requirements

### Requirement: NFR-REL-017 The History work in the background does not delay or stop the recording
While a session is `created`, `running` or `paused`, the station SHALL NOT start the recompute of a stored session in the background. It SHALL continue this work after the end of the session. When one History operation has an internal error, the station SHALL give an error for this operation only, and SHALL store the next shots.

Priority: M (Must) · Milestone: - · Ref: 16 §6

#### Scenario: Update with an old library
- **WHEN** the station starts with 40 sessions of an older core version, and a session starts at once (`crates/oosst-station/src/history/tests_writer.rs`)
- **THEN** the station recomputes no more session while the session is `running` or `paused`, and it recomputes all 40 sessions after the end

#### Scenario: Internal error in one operation
- **WHEN** a History operation panics while a session runs
- **THEN** the operation gives an error, `history.errors` of `GET /api/v1/diagnostics` counts it, and the next save of the session is good

#### Scenario: Other file in the backup folder
- **WHEN** the backup folder has a file with a name such as `oosst-my-library-copy1-auto.db` (`crates/oosst-station/src/history/backups.rs`)
- **THEN** the list of the backups does not show it, and the daily backup continues
