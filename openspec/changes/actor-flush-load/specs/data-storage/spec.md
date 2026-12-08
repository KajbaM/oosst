## MODIFIED Requirements

### Requirement: FR-DATA-002 Continuous persistence
The station SHALL commit each accepted shot with its trace before it publishes the shot, and SHALL write the open stream chunk at least every `storage.stream_flush_ms` (default 1000 ms). When the session state did not change since the last write, the periodic write SHALL write the stream chunks and the session duration only, and SHALL write the full session snapshot at least every 10 × `storage.stream_flush_ms`.

Priority: M (Must) · Milestone: M4 · Ref: 16 §1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station process is killed with SIGKILL while a simulator session records, and the station starts again
- **THEN** the session is `recovered`, each shot that the station published with `shot.created` is stored with the same score, the stored trace ends at most 1 s before the last published sample, and `PRAGMA integrity_check` is `ok`

#### Scenario: Shot is committed before it is published
- **WHEN** a client receives `shot.created` for a shot
- **THEN** the library already has the shot with the same `score_tenths` and its trace samples

#### Scenario: Storage failure
- **WHEN** the library refuses the write of a new shot
- **THEN** the command fails with "History write failed", the session goes to `paused`, and the station publishes no `shot.created` for the shot

#### Scenario: Periodic write without a change
- **WHEN** a running camera session has 900 shots, and no shot, edit or lifecycle change occurs during 20 periodic writes
- **THEN** each of the 20 writes stores the new stream chunks, `duration_us` and `updated_utc`, and the station writes `snapshot_json` in 2 of the 20 writes

#### Scenario: Recovered session after a quiet period
- **WHEN** the station process is killed with SIGKILL 9 s after the last shot of a running session, and the station starts again
- **THEN** the session is `recovered` with all its published shots, its `duration_us` is at most 1 s less than the session time of the last published sample, and its snapshot is at most 10 s older than that sample
