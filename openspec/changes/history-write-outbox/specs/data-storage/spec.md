## MODIFIED Requirements

### Requirement: FR-DATA-002 Continuous persistence
The station SHALL commit each accepted shot with its trace before it publishes the shot, and SHALL write the open stream chunk at least every `storage.stream_flush_ms` (default 1000 ms). Without a state change, a periodic write SHALL store only the chunks and the duration, and the full snapshot SHALL follow at least every 10 × `storage.stream_flush_ms`. The station SHALL continue to receive and publish aim samples while a commit is in progress. It SHALL hold each other session message and each command answer until the commit that contains the change. When a commit takes longer than the write interval, the next write SHALL start at the end of the commit.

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

#### Scenario: Shot during a slow commit
- **WHEN** a shot occurs while a periodic write is in progress for 2 s
- **THEN** the station publishes `shot.created` after the commit of the next write, and the stored shot has the same `score_tenths`, trace samples and metrics as the same shot without a slow commit

#### Scenario: Changes during a slow commit
- **WHEN** ten changes of the session state occur while one write is in progress
- **THEN** the station stores them with one more write, and the clients receive their messages in the order of the changes after that commit
