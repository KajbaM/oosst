## MODIFIED Requirements

### Requirement: FR-DATA-001 SQLite library with versioned schema and tested migrations
The station SHALL keep the library in one SQLite database with `PRAGMA application_id` `0x4F4F5354` and the schema version in `PRAGMA user_version`, SHALL migrate an older library forward in one transaction per version after a pre-migration backup, and SHALL refuse an unrelated or newer database without a change.

Priority: M (Must) · Milestone: M4 · Ref: 16 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station opens the version-1 fixture library of the first release
- **THEN** it writes `backups/pre-migration-v1.db` next to the library, migrates the library to the latest schema version with one `schema_migration` row per version, `PRAGMA integrity_check` is `ok`, and the reads give the sessions, shots and traces of the fixture

#### Scenario: Unrelated or newer database
- **WHEN** the station opens a SQLite file with other tables and no OOSST application id, or a library with a `user_version` above the latest version of the build
- **THEN** it refuses the file with a message that says "unrelated" or "Install a newer station", and the file does not change

#### Scenario: Calibration tables are added by migration
- **WHEN** the station opens a library at the previous schema version
- **THEN** a transactional migration adds calibration_profile, calibration_version and calibration_event, and the migration test passes on the previous-version fixture

### Requirement: FR-DATA-002 Continuous persistence
The station SHALL commit each accepted shot with its trace before it publishes the shot, and SHALL write the open stream chunk at least every `storage.stream_flush_ms` (default 1000 ms).

Priority: M (Must) · Milestone: M4 · Ref: 16 §1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station process is killed with SIGKILL while a simulator session records, and the station starts again
- **THEN** the session is `recovered`, each shot that the station published with `shot.created` is stored with the same score, the stored trace ends at most 1 s before the last published sample, and `PRAGMA integrity_check` is `ok`

#### Scenario: Shot is committed before it is published
- **WHEN** a client receives `shot.created` for a shot
- **THEN** the library already has the shot with the same `score_tenths` and its trace samples

#### Scenario: Storage failure
- **WHEN** the library refuses the write of a new shot
- **THEN** the command fails with "History write failed", the session goes to `paused`, and the station publishes no `shot.created` for the shot

### Requirement: FR-DATA-003 Stream kinds aim.v1, audio.env.v1 and sys.perf.v1 stored in chunks
The station SHALL store the `aim.v1`, `audio.env.v1` and `sys.perf.v1` streams of a session as `stream_chunk` rows in the binary chunk format of docs/16 §5, each chunk shorter than 1 s.

Priority: M (Must) · Milestone: M4 · Ref: 16 §5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a running session stores 3 s of aim samples with a gap break and a new episode
- **THEN** each `stream_chunk` row spans less than 1 s, the episode boundary starts a new chunk, the open chunk is stored before it closes, and the read gives back each sample with its break flags

#### Scenario: Chunk encoding
- **WHEN** the core encodes an `aim.v1`, `audio.env.v1` or `sys.perf.v1` chunk
- **THEN** the bytes equal the golden bytes of the stream tests, the decode gives back the records bit for bit at any chunk boundary, and a time that goes back is refused with `NonMonotonicTime`

#### Scenario: Audio envelope and perf streams are stored
- **WHEN** a session records with audio on
- **THEN** the library stores audio.env.v1 at 500 Hz and sys.perf.v1 in chunks of at most 1 s, and replay reads them back bit-exact

### Requirement: FR-DATA-007 Recompute job for derived data, with a version stamp
The station SHALL re-derive the scores, counted values, totals and shot metrics of an ended stored session from its stored inputs with `POST /api/v1/sessions/{id}/recompute`, and SHALL stamp the result with the core version in `computed_with`.

Priority: M (Must) · Milestone: M6 · Ref: 16 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client starts the recompute job for an ended session with a stored score that the current core computes differently
- **THEN** the answer lists the changed shot numbers and has `computed_with` equal to the core version, the shot, the totals and the `shot_metric` rows have the new values, an `audit_entry` row with the action `rescore` is added, and a second run changes nothing

#### Scenario: Recompute refused
- **WHEN** a client starts the recompute job for an active session, for an unknown session, or with a control time outside its range
- **THEN** the station answers 409, 404 or 400, and the library does not change

#### Scenario: Recompute follows the calibration timeline
- **WHEN** the recompute job runs on a session with two calibration versions
- **THEN** each aim sample and shot is recomputed from raw detections with the version in force at its time, and the results carry the core version stamp
