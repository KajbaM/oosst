# Data Storage Specification

## Purpose
The library database, continuous persistence, stream chunks, recompute, datasets, import, export, backups and the diagnostics bundle. Narrative: `docs/design/16-data-model-and-storage.md`.

## Requirements

### Requirement: FR-DATA-001 SQLite library with versioned schema and tested migrations
The station SHALL keep the library in one SQLite database with `PRAGMA application_id` `0x4F4F5354` and the schema version in `PRAGMA user_version`, SHALL migrate an older library forward in one transaction per version after a pre-migration backup, and SHALL refuse an unrelated or newer database without a change.

Priority: M (Must) · Milestone: M4 · Ref: 16 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station opens the version-1 fixture library of the first release
- **THEN** it writes `backups/pre-migration-v1.db` next to the library, migrates the library to the latest schema version with one `schema_migration` row per version, `PRAGMA integrity_check` is `ok`, and the reads give the sessions, shots and traces of the fixture

#### Scenario: Unrelated or newer database
- **WHEN** the station opens a SQLite file with other tables and no OOSST application id, or a library with a `user_version` above the latest version of the build
- **THEN** it refuses the file with a message that says "unrelated" or "Install a newer station", and the file does not change

#### Scenario: Calibration tables are added by migration
- **WHEN** the station opens a library at the previous schema version
- **THEN** a transactional migration adds calibration_profile, calibration_version and calibration_event, and the migration test passes on the previous-version fixture

#### Scenario: The migration to version 13 keeps the shots
- **WHEN** the station opens a library of schema version 12 with ended, recovered and running sessions, and one session has a shot without a shot row
- **THEN** it writes `backups/pre-migration-v12.db`, each session with all shot rows has an empty shot list in its session row, the session with the missing shot row keeps its shot list, each read gives the same sessions, shots, totals and shot details as before the migration, and the import of a version-12 `.oosst` file gives the same session as before

### Requirement: FR-DATA-002 Continuous persistence
The station SHALL commit each accepted shot with its trace before it publishes the shot, and SHALL write the open stream chunk at least every `storage.stream_flush_ms` (default 1000 ms). Without a state change, a periodic write SHALL store only the chunks and the duration, and the full snapshot SHALL follow at least every 10 × `storage.stream_flush_ms`. A commit SHALL NOT stop the aim samples.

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

#### Scenario: Messages during a commit
- **WHEN** a commit is in progress, also when it takes longer than `storage.stream_flush_ms`
- **THEN** the station continues to receive and publish aim samples, it holds each other session message and each command answer until the commit that contains the change, and the next write starts at the end of the commit

#### Scenario: Shot during a slow commit
- **WHEN** a shot occurs while a periodic write is in progress for 2 s
- **THEN** the station publishes `shot.created` after the commit of the next write, and the stored shot has the same `score_tenths`, trace samples and metrics as the same shot without a slow commit

#### Scenario: Changes during a slow commit
- **WHEN** ten changes of the session state occur while one write is in progress
- **THEN** the station stores them with one more write, and the clients receive their messages in the order of the changes after that commit

### Requirement: FR-DATA-003 Stream kinds aim.v1, audio.env.v1 and sys.perf.v1 stored in chunks
The station SHALL store the `aim.v1`, `audio.env.v1` and `sys.perf.v1` streams of a session as `stream_chunk` rows in the binary chunk format of docs/16 §5, each chunk shorter than 1 s. While a session runs, `aim.v1` SHALL have one record for each processed camera frame, with the flags of the frame.

Priority: M (Must) · Milestone: M4 · Ref: 16 §5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a running session stores 3 s of aim samples with a gap break and a new episode
- **THEN** each `stream_chunk` row spans less than 1 s, the episode boundary starts a new chunk, the open chunk is stored before it closes, and the read gives back each sample with its break flags

#### Scenario: Chunk encoding
- **WHEN** the core encodes an `aim.v1`, `audio.env.v1` or `sys.perf.v1` chunk
- **THEN** the bytes equal the golden bytes of the stream tests, the decode gives back the records bit for bit at any chunk boundary, and a time that goes back is refused with `NonMonotonicTime`

#### Scenario: Audio envelope and perf streams are stored
- **WHEN** a session records with audio on
- **THEN** the library stores audio.env.v1 at 500 Hz and sys.perf.v1 in chunks of at most 1 s, and replay reads them back bit-exact

#### Scenario: Confidence and methods of a camera sample
- **WHEN** a session stores a break, two camera samples with the confidence bytes 100 and 101 and the method masks 1 and 3, and one sample without a camera detection
- **THEN** the `aim.v1` records have the confidence bytes 0, 100, 101 and 255 and the masks 0, 1, 3 and 0

#### Scenario: One record for each processed frame
- **WHEN** a camera session gets 300 frames with two frames that fail the jump gate in a trace, a loss of 50 frames and 20 valid samples outside the canvas while the trace is held
- **THEN** the stream has 300 records with consecutive frame numbers and the reason flags of the rejected frames, and the samples outside each trace have the flag `OFF_TRACE`
- **AND** the stored trace equals the live trace: the two rejected frames are no break, and the loss is a break

#### Scenario: Frame from before the start
- **WHEN** a camera session starts, and then the last four frames from before the start arrive
- **THEN** the session stores none of them, they are not in the live trace, and the first record is the first frame after the start

#### Scenario: Frame with a wrong time stamp
- **WHEN** a frame without a target has a time 100 ms after the next trace samples
- **THEN** the next writes succeed and store each trace sample

### Requirement: FR-DATA-007 Recompute job for derived data, with a version stamp
The station SHALL re-derive the scores, counted values, totals and shot metrics of an ended stored session from its stored inputs with `POST /api/v1/sessions/{id}/recompute`, and SHALL stamp the result with the core version in `computed_with`.

Priority: M (Must) · Milestone: M6 · Ref: 16 §6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client starts the recompute job for an ended session with a stored score that the current core computes differently
- **THEN** the answer lists the changed shot numbers and has `computed_with` equal to the core version, the shot, the totals and the `shot_metric` rows have the new values, an `audit_entry` row with the action `rescore` is added, and a second run changes nothing

#### Scenario: Recompute refused
- **WHEN** a client starts the recompute job for an active session, for an unknown session, or with a control time outside its range
- **THEN** the station answers 409, 404 or 400, and the library does not change

#### Scenario: Recompute follows the calibration timeline
- **WHEN** the recompute job runs on a session with two calibration versions
- **THEN** each aim sample and shot is recomputed from raw detections with the version in force at its time, and the results carry the core version stamp

#### Scenario: Corrected miss outside its window
- **WHEN** a correction in History moves a miss outside its series window onto the target
- **THEN** the shot gets its new score, and it counts 0 with the stored policy `zero` and its score with the policy `flag`

### Requirement: FR-DATA-009 record-raw and replay tools for datasets
`record-raw` SHALL record frames, audio, device, mode, controls and calibration into a dataset (docs/19 §3.1). It SHALL not block the capture of a real camera, and with `--simulate` it SHALL lose no data. `replay --emit` SHALL play a dataset through the live pipeline and write shots, decisions and metrics. A replay SHALL drop no data, SHALL not depend on CPU load, and SHALL fail on lost data.

Priority: M (Must) · Milestone: M6 · Ref: 19 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `record-raw --simulate <scenario> --duration 3 --out <dir>` runs (`crates/oosst-station/tests/record_raw.rs`)
- **THEN** the folder has `manifest.json` with `schema` `oosst.dataset.v1` and `complete` true, `frames.raw.zst` with 250 to 320 records in time order at 100 fps, and 2.5 s to 3.3 s of audio

#### Scenario: Recording of an input that loses samples
- **WHEN** the audio input loses 60 samples during a recording (`crates/oosst-station/src/recording/writer_tests.rs`)
- **THEN** the audio has silence in their place, so each later sound keeps its time, and the manifest has the 60 lost samples and `complete` false

#### Scenario: Recording of an input that comes back
- **WHEN** the camera or the microphone is lost during a recording and opens again
- **THEN** the later frames of the camera keep the clock of the dataset, and the audio ends at the loss of the microphone. The manifest then counts the later samples as lost and has `complete` false

#### Scenario: Recording into a folder that has a dataset
- **WHEN** `record-raw --out <dir>` runs and `<dir>` has a file of a dataset (`crates/oosst-station/tests/record_raw.rs`)
- **THEN** `record-raw` exits with an error that names the file, and the files of the first recording do not change

#### Scenario: Replay emits the outputs
- **WHEN** `replay <dir> --emit expected.json` plays a 15 s synthetic recording twice (`crates/oosst-station/tests/replay.rs`)
- **THEN** each `expected.json` has the shots of the scenario ground truth (`truth.json`) within the docs/19 §3.3 tolerances, the sound decisions and the core version, and the two replays agree within the same tolerances

#### Scenario: Golden gate
- **WHEN** `oosst_core::dataset::compare` checks a replay against `expected.json` (`crates/oosst-core/src/dataset.rs`), and `cargo xtask golden` replays each `testdata/golden/<name>`
- **THEN** a time more than 500 µs off, a position more than the tolerance off, a score off by more than 1 tenth near a 0.1 boundary (exact elsewhere), or other sound decisions each give a difference that names the shot, and the gate fails with the dataset name

#### Scenario: Replay with a slow pipeline
- **WHEN** a dataset is replayed once without a delay and once with a vision delay of 30 ms per frame in replay mode (`OOSST_REPLAY_VISION_DELAY_US=30000`)
- **THEN** both replays have the same shots and the same sound decisions within the docs/19 §3.3 tolerances, and both report 0 dropped frames and 0 dropped audio samples

#### Scenario: Decision timeout on the data clock
- **WHEN** the newest processed frame of a replay is before the decision timeout of a sound candidate, and the wall clock is after it
- **THEN** the decision waits for the next frame, and the decision is not forced by the timeout

#### Scenario: Replay that drops data fails
- **WHEN** a replay skips a frame of the dataset, or it drops a frame or an audio sample
- **THEN** `replay` writes the number of skipped frames, dropped frames, dropped audio samples and timeout decisions, and it exits with an error

#### Scenario: Live capture keeps drop-oldest
- **WHEN** a camera session runs with a real camera, or a live session runs with the simulator, and the vision worker is late
- **THEN** the capture thread does not wait: it drops the oldest frame and counts it in `pipeline_drops` (A4)

#### Scenario: Simulated recording with a slow pipeline
- **WHEN** `record-raw --simulate` records a 15 s scenario with a vision delay of 30 ms per frame (`OOSST_REPLAY_VISION_DELAY_US=30000`, `crates/oosst-station/tests/record_raw.rs`)
- **THEN** the manifest has `complete` true, the dataset has each frame of the scenario that the scenario does not drop itself (`camera.drop_probability`), the frames and the audio cover the same time window with the full duration (1501 frames at 100 fps and 720 000 samples at 48 kHz), the simulated camera reports 0 late frames, and a replay of the dataset gives the shots of `truth.json` within the docs/19 §3.3 tolerances

#### Scenario: Simulated recording that hits the safety limit
- **WHEN** a lossless recording does not reach the end of its duration within 10 × the duration plus 30 s
- **THEN** `record-raw` ends the recording, writes `complete` false with the reason in the manifest, and exits with an error

#### Scenario: A dataset run does not change the data of the user
- **WHEN** `record-raw --simulate` and `replay` run without the `OOSST_*_PATH` overrides (`crates/oosst-station/tests/locations.rs`)
- **THEN** the settings folder and the library folder of the user do not change, the station uses the default settings, and it deletes its temporary folder at the end

#### Scenario: Replay with late audio
- **WHEN** the audio of a replay starts 6 s late, longer than the frame history (`OOSST_REPLAY_AUDIO_DELAY_US=6000000`, `crates/oosst-station/tests/replay.rs`)
- **THEN** the dataset camera waits for the audio, the microphone is not reported as lost, and the shots and the sound decisions are the same as in `expected.json`

#### Scenario: Synthetic golden datasets
- **WHEN** `cargo xtask golden` replays `synthetic_ap10_edge` (partial target, spikes, lost frames) and `synthetic_ap10_neighbour` (neighbour shots, handling noise)
- **THEN** the replay gives the 4 and 5 shots of the scenario ground truth within the docs/19 §3.3 tolerances, no spike moves a shot, and each other sound is rejected with its reason

#### Scenario: Replay that is late at its start
- **WHEN** a session of a replay reads its first samples, and the replay is 5 s behind the clock of the computer (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** the session gets each sample from the first one; with a live source, it gets only the samples of the last `trace.gap_break_ms`

#### Scenario: Replay with a slow disk
- **WHEN** the library of a replay needs longer for a write than the interval of the periodic writes, for example 1 s (`crates/oosst-station/src/session_actor/tests_outbox.rs`)
- **THEN** the session actor runs the commands of a full interval between two writes, and the replay ends with the shots and the sound decisions of `expected.json`

#### Scenario: First frame of a replay
- **WHEN** the station needs some seconds for its start before a replay, for example with a slow disk (`crates/oosst-station/src/sim/camera.rs`)
- **THEN** the dataset camera starts with the first frame of the dataset, and a camera that opens again goes on after its last frame

#### Scenario: End of a replay during a decision
- **WHEN** the shot decider took the last sound of a replay, and the decision or its write is not complete (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** the replay does not end

#### Scenario: Replay that does not end
- **WHEN** a replay is not complete at its safety limit
- **THEN** the error gives the time of the frames and of the audio that are left, and the number of sounds without a decision

#### Scenario: Replay with a slow input loop
- **WHEN** the input loop of a replay waits longer than the frame history holds, for example because each sync of the disk needs 3 s (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** the vision thread waits for the input loop, the session gets each sample, and the replay reports 0 cursor jumps

### Requirement: FR-DATA-005 Import .oosst with conflict handling (transactional)
The station SHALL import a `.oosst` session file in one transaction: a new session is added with its missing dependencies, an identical session changes nothing, and for a different session with the same id the user selects Replace, Copy or Cancel (`21` Q-DATA-12).

Priority: M (Must) · Milestone: M8 · Ref: 16 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: New session
- **WHEN** the user imports a `.oosst` file of a session that the library does not have
- **THEN** the session is in the History list with all its shots, traces and metrics, and its shooter, equipment profile, calibration profile and custom target are added when the library does not have them

#### Scenario: Identical session
- **WHEN** the user imports a file of a session that the library has with the same content
- **THEN** nothing changes and the answer has `"status": "identical"`

#### Scenario: File from before an update
- **WHEN** the user exports a session, updates OOSST, and imports the file, and the new version computed the stored session again (`crates/oosst-station/tests/release_upgrade.rs`)
- **THEN** the answer is `identical`, also for a second import of such a file, the stored session does not change, and the user gets no question
- **AND** when the user changed the session after the export, the station asks as for other content

#### Scenario: Import after an internal error
- **WHEN** an import stops with an internal error, and the user imports a file again (`crates/oosst-station/src/history/tests_import.rs`)
- **THEN** the second import works without a new start of the station

#### Scenario: Conflict
- **WHEN** the user imports a file of a session that the library has with other content
- **THEN** the station answers 409 `conflict` with both titles and start times, and the History view asks "Replace", "Copy" or "Cancel"; Replace imports again with `on_conflict=replace` and the stored session is replaced; Cancel changes nothing

#### Scenario: File of a deleted session
- **WHEN** the user deletes a session in History, and imports its file before the end of the undo time (`crates/oosst-station/tests/session_archive.rs`)
- **THEN** the station imports the session without the conflict question, and the session stays in the History list after the undo time

#### Scenario: File without the heart rate of the stored session
- **WHEN** the stored session has physiology streams, and the user imports a normal export of it, which has none (NFR-SEC-006), first unchanged and then with another title and Replace (`crates/oosst-station/src/history/tests_sensors.rs`)
- **THEN** the first import is `identical`, and after Replace the session has the new title and its stored physiology streams

#### Scenario: Refused file
- **WHEN** the file is not an OOSST library, has a newer schema version, has a view or a trigger that no OOSST library has, or does not hold exactly one session (`crates/oosst-station/src/history/archive_tests.rs`)
- **THEN** the station answers 400 and the library does not change

#### Scenario: Transaction
- **WHEN** a write fails in the middle of an import
- **THEN** the library has none of the rows of the file

#### Scenario: Import as copy
- **WHEN** the user selects "Copy" in the conflict prompt, and the client imports again with `on_conflict=copy`
- **THEN** the station answers `"status": "copied"` with the new session id, the History list has the stored session unchanged and a new session with the shots, traces, metrics, annotations and attachments of the file, no row of the new session has an id of the stored session, and the new session has an audit entry that names the id of the source session

#### Scenario: Invalid conflict choice
- **WHEN** a client imports with an `on_conflict` value other than `replace` or `copy`
- **THEN** the station answers 400 `invalid_args` and the library does not change

#### Scenario: Answer to a refused upload
- **WHEN** the station refuses an import before it has the complete file, for example because the disk is full, and the client sends the rest of the file (`crates/oosst-station/tests/session_archive.rs`)
- **THEN** the station reads the rest and keeps nothing of it, and the client gets the answer with the reason

#### Scenario: Replace of the held ended session stays
- **WHEN** the user ends a session in Live, and then imports a file of the same session with other content with `on_conflict=replace`
- **THEN** the answer has `"status": "replaced"`, Live has no session, 2 s later the stored session still has the content of the file, and a later change of the notes keeps the title of the file (`crates/oosst-station/tests/session_archive.rs`)

#### Scenario: Replace of the active session is refused
- **WHEN** a client imports a file with `on_conflict=replace` for the created, running or paused session
- **THEN** the station answers 409 `invalid_state`, the session continues, and the library does not change

#### Scenario: File with unreadable data
- **WHEN** the user imports a session file whose session data cannot be read (`crates/oosst-station/src/history/tests_backup.rs`)
- **THEN** the station refuses the file and the library does not change

#### Scenario: Session file of a session with a target swap
- **WHEN** a camera session with a target swap is exported and imported in another library
- **THEN** the file has the calibration profile of each target, and the import keeps the scores and the calibration events

#### Scenario: The page after an import
- **WHEN** History shows shot 4 of a session and the user imports a session with two shots (`web/e2e/episodeReplay.spec.ts`)
- **THEN** History opens the imported session with its shot 2

#### Scenario: Rows of other tables
- **WHEN** a prepared file has a `paired_client` row and an `app_setting` row, each with a `session_id` column (`crates/oosst-station/src/history/archive_tests.rs`)
- **THEN** the import adds the session, and the library has no new paired client and no new setting

#### Scenario: Library with its own calibration of a target
- **WHEN** the library has a calibration profile for the equipment and the second target of a session file, with another id than in the file (`crates/oosst-station/src/history/tests_faces.rs`)
- **THEN** the import adds the calibration versions of the file to the profile of the library and keeps the calibration events of both faces, the current version of that profile does not change, and a second import of the file is `identical`

#### Scenario: File with a wrong value
- **WHEN** a session file has a damaged page or index, a value of a type that its column does not have, a text that is not UTF-8, a `*_json` column without JSON, a number above 2^53 (also in JSON or as a time in a stream), a wrong frame size, no value in a required column, a target definition that the target editor refuses, also one of a target swap, or a part of a stream that does not decode (`crates/oosst-station/src/history/archive_tests.rs`)
- **THEN** the station answers 400 with the name of the column, the target or the stream, and the library does not change, so that the session list and the other sessions stay readable

#### Scenario: File with a damaged header
- **WHEN** the header of a session file has a wrong write version, a wrong text encoding, or a schema version that is not the last migration of the file (`fr_data_005_a_file_with_a_damaged_header_is_refused`)
- **THEN** the station answers 400 with the name of this field, and the library does not change

#### Scenario: File with a number that the statistics cannot read
- **WHEN** a shot of a session file has a number above 32 bits or a control time outside its limits, or a phase has such an index
- **THEN** the station answers 400 with the name of the column, and the library does not change

### Requirement: FR-DATA-004 Session export formats
The system SHALL export a session as a `.oosst` session file, CSV of the shots and of the trace, a JSON summary, a PDF report and PNG or SVG images of the target. An export SHALL need no free space on the disk of the station.

Priority: M (Must) · Milestone: M8 · Ref: 16 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: File name with letters outside ASCII
- **WHEN** the title of the session is "Škofja Loka: 1/2", and the user exports the shots CSV (`web/src/exports.test.ts`)
- **THEN** the name of the file is `Škofja_Loka__1_2-shots.csv`

#### Scenario: Shots CSV has one row per shot with the docs/16 columns
- **WHEN** the user exports the shots CSV of a saved session with 5 shots, one of them deleted
- **THEN** the file has a header row and 5 shot rows, the columns `session_id` to `out_of_window` of docs/16 §7 and one column per metric key, and the deleted shot has the status `deleted` and an empty number

#### Scenario: Scores in the CSV are formatted from tenths
- **WHEN** a shot has `score_tenths` 106
- **THEN** its `score_dec` field is `10.6` and its `score_int` field is the integer score

#### Scenario: CSV fields are quoted when necessary
- **WHEN** the session shooter name contains a comma or a double quote
- **THEN** the field is in double quotes, a double quote in it is doubled, and the line ends are CRLF

#### Scenario: Shooter that is not in the library
- **WHEN** a session from another computer has the shooter name "Ana", and the library does not have this shooter (`web/src/historySession.test.tsx`)
- **THEN** the files, the PDF report and the share dialog get the name "Ana", as the heading of the session shows it

#### Scenario: Trace CSV marks the gaps
- **WHEN** the user exports the trace CSV of a shot whose trace has a gap
- **THEN** each sample is one row with `shot, t_s, rel_s, x_mm, y_mm, flags, kind`, the first sample after the gap has the flag `break`, and `kind` separates sighter 1 from match shot 1

#### Scenario: JSON summary is versioned and has no raw streams
- **WHEN** the user exports the JSON summary
- **THEN** the document has `schema` `oosst.summary.v1`, the core version, the session metadata, the series, the shots with integer tenths and their metrics, and no trace samples or audio

#### Scenario: Target image export
- **WHEN** the user exports the target as SVG
- **THEN** the file is the target face in true nominal mm with one circle of the projectile diameter per valid shot, and the PNG export is the target canvas as shown

#### Scenario: Session file export
- **WHEN** the user exports the `.oosst` session file
- **THEN** the file is a SQLite library with the same schema and exactly one session with its rows and its shooter, equipment profile, calibration profile and custom target (docs/16 §7)

#### Scenario: PDF report export
- **WHEN** the user exports the PDF report
- **THEN** the file is a PDF of the selected report sections (FR-PAR-015, docs/13 §8)

#### Scenario: Metrics are not loaded
- **WHEN** the browser does not have the shot metrics of the session for the selected control time
- **THEN** the export of the shots CSV, the JSON summary and the PDF report is disabled, and the report shortcut shows a message

#### Scenario: Session with two target faces
- **WHEN** a session has shots on two target faces and the user exports the SVG or the PDF report (`fr_mod_008_svg_draws_each_shot_on_its_own_face`)
- **THEN** the drawing has both faces, and each shot is on the face that it was shot on

#### Scenario: Export on a full disk
- **WHEN** the disk of the station is full, or its temporary folder is not usable, and the user exports the `.oosst` session file (`crates/oosst-station/tests/session_archive.rs`)
- **THEN** the browser downloads the complete session file

#### Scenario: Calibration shots in the JSON summary
- **WHEN** the user exports the JSON summary of a session with one calibration shot and one match shot
- **THEN** the shot list has both shots, and `series` has only the series of the match shot

#### Scenario: CSV for a spreadsheet with a decimal comma
- **WHEN** the user exports "Shots (CSV, decimal comma)" or "Trace (CSV, decimal comma)" (`fr_data_004_csv_for_a_spreadsheet_with_a_decimal_comma`)
- **THEN** the file has the same rows and columns, a semicolon between the fields, a decimal comma in each number and the UTF-8 mark at its start, and the score of 106 tenths is `10,6`

### Requirement: FR-DATA-006 Automatic daily backups with a keep count
The station SHALL write an automatic backup of the library at the start and then once per day, SHALL keep the newest `storage.backups_keep` automatic backups (default 7, 0: none) and every manual backup, and SHALL restore a backup on request. Both SHALL run only without an open session. It SHALL list only complete backups and refuse a damaged one. A restore SHALL keep the paired clients.

Priority: S (Should) · Milestone: M9 · Ref: 16 §8 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a station starts with a library (`crates/oosst-station/tests/data_page.rs`)
- **THEN** the data page lists an automatic backup, and a backup restored after the session ends brings the stored sessions back, while restore answers 409 during an open session

#### Scenario: Seven automatic backups are kept
- **WHEN** the library folder has more automatic backups than `storage.backups_keep` (`crates/oosst-station/src/history/backups.rs`)
- **THEN** the prune keeps the newest seven automatic backups and every manual backup

#### Scenario: The keep count is a setting
- **WHEN** the prune runs with `storage.backups_keep` 3, then 0 (`crates/oosst-station/src/history/backups.rs`)
- **THEN** it keeps the newest three automatic backups, then none; the default of the settings schema is 7

#### Scenario: Incomplete backup
- **WHEN** a backup stops with an error, or a power loss leaves an incomplete file (`crates/oosst-station/src/history/backups.rs`)
- **THEN** no backup of this day is in the list, the next backup deletes the incomplete file, and the station writes the backup of the day

#### Scenario: Damaged backup
- **WHEN** the owner restores a backup whose second half has no content (`crates/oosst-station/src/history/tests_backup.rs`)
- **THEN** the station refuses it with 409 `damaged_backup`, and the library does not change

#### Scenario: Restore of a backup of an open session
- **WHEN** a backup has a running session and a discarded session, and the owner restores it (`crates/oosst-station/src/history/tests_backup.rs`)
- **THEN** the running session is `recovered` and can be deleted, and the discarded session is not in the library

#### Scenario: Paired clients after a restore
- **WHEN** the owner revokes a client and pairs another one after a backup, and then restores the backup (`crates/oosst-station/src/history/tests_backup.rs`)
- **THEN** the revoked client stays revoked, the new client stays paired, and the station keeps its id

#### Scenario: Backup during a write
- **WHEN** a backup runs while a write of the library is open (`crates/oosst-station/src/history/tests_backup.rs`)
- **THEN** the backup has the last committed content, and neither waits for the other

#### Scenario: Wrong clock
- **WHEN** the folder has 7 automatic backups with later times than the clock of the computer, and the station writes the backup of the day (`crates/oosst-station/src/history/tests_backup.rs`)
- **THEN** the new backup stays, the oldest of the others is deleted, and the next check of this day writes no backup

#### Scenario: No automatic backups
- **WHEN** `storage.backups_keep` is 0 and the backup of the day is due
- **THEN** the station deletes the automatic backups and writes none

#### Scenario: Daily backup without room
- **WHEN** the disk has no room for the automatic backup of the day (`crates/oosst-station/src/history/backups.rs`)
- **THEN** the station first deletes the oldest automatic backups that the keep count deletes after the new backup, and then tries the backup; when their size is not sufficient, it deletes none

### Requirement: FR-DATA-008 Diagnostics bundle export
The owner SHALL download a diagnostics bundle: one JSON file with the station diagnostics, the about data (versions, licence), the app and camera settings and the last lines of the log.

Priority: S (Should) · Milestone: M9 · Ref: 14 §11 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the owner requests `GET /api/v1/diagnostics/bundle` (`crates/oosst-station/tests/about.rs`), or clicks "Download diagnostics bundle" in the Diagnostics view (`web/e2e/about.spec.ts`)
- **THEN** the download `oosst-diagnostics.json` has `schema` `oosst.diagnostics_bundle.v1`, the about data with the licence, the station diagnostics and the app settings; the route is an owner route

#### Scenario: Log lines
- **WHEN** the owner requests the bundle (`crates/oosst-station/tests/log_file.rs`)
- **THEN** its key `log` has the last lines of the log files, the oldest line first, and 512 KB at most

### Requirement: FR-DATA-010 Log files of the station
The station SHALL write its log to files in the folder `logs` beside the library, also the lines from before the library opens, a start error, and a panic. They SHALL use 25 MB at most. A thread that logs SHALL NOT wait for the disk or the standard output. The diagnostics SHALL show the lost lines and the last write error. The files SHALL NOT have the content of network messages.

Priority: S (Should) · Milestone: M9 · Ref: 14 §11 · Origin: `docs/design/14` §11 (rotating files), 2026-12-24

#### Scenario: Normal start
- **WHEN** the station starts two times with the same library (`crates/oosst-station/tests/log_file.rs`)
- **THEN** `logs/oosst.log` beside the library has the line "storage locations" of both starts

#### Scenario: Start with a damaged library
- **WHEN** the station starts with a damaged library file (`crates/oosst-station/tests/log_file.rs`)
- **THEN** the station ends with an error, and the last line of the log file has the reason

#### Scenario: Stop request
- **WHEN** the station gets `SIGTERM` while a session is open (`crates/oosst-station/tests/orderly_stop.rs`)
- **THEN** the log file has the line "history library closed"

#### Scenario: Panic and terminal colours
- **WHEN** a thread of the station panics (`crates/oosst-station/src/logging.rs`)
- **THEN** the log file has a line with the message, the thread and the place in the code, and the file has no terminal colour codes

#### Scenario: Full file
- **WHEN** a line does not fit in the current file (`crates/oosst-station/src/log_file.rs`)
- **THEN** each file gets the next age, the oldest of the five files goes away, and the line is in a new `oosst.log`

#### Scenario: Slow or full disk
- **WHEN** the queue of the log is full, or the disk refuses a line
- **THEN** the station continues, `station.log.lost_lines` of the diagnostics counts the line, and the Diagnostics view shows the section "Log" with a warning or the error also in the simple mode

#### Scenario: Standard output that nobody reads
- **WHEN** the reader of the standard output stops, for example a paused terminal or a log service, and the station logs more lines than the pipe takes (`crates/oosst-station/src/logging.rs`)
- **THEN** no thread of the station waits; the log files have the lines, and the standard output has a line with the number of its lost lines when the reader continues

#### Scenario: Content of network messages
- **WHEN** the log level is `debug` or `trace` and a network library logs a message at this level
- **THEN** the log files do not have this line

### Requirement: FR-DATA-012 Check of recorded camera images
`check-images <dir>` SHALL run the decoder, the detectors and the tracker of the camera pipeline on each frame of a dataset, with the settings and the scale of the recording. It SHALL show the number of frames with the target, and each time without the target with its reasons. It SHALL start no station and SHALL not change the data of the user.

Priority: C (Could) · Milestone: M9 · Ref: 19 §3.2 · Origin: change `check-images`

#### Scenario: Downloaded recording
- **WHEN** `check-images <dir> --out <dir>` runs on the unpacked camera images of a simulated session (`crates/oosst-station/tests/camera_images.rs`)
- **THEN** `frames.csv` has one row for each frame, and the report has the number of the rows with the target

#### Scenario: Time without a target
- **WHEN** the detection refuses three frames in a row, two without a disc and one because of a jump (`crates/oosst-station/src/camera/check_images.rs`)
- **THEN** the report shows the start and the end of this time, with "no disc 2, jump 1"

#### Scenario: Settings of the recording
- **WHEN** the dataset has `diagnostics.json` with other detector settings and no locked scale
- **THEN** the check uses these settings and does not expect a radius

### Requirement: FR-DATA-011 Camera images for a problem report
The owner SHALL record the camera images for 10 s while the station tracks, and SHALL download them as one file that `replay` can play after it is unpacked. The recording SHALL not delay the camera pipeline, SHALL end at 256 MB of images, and SHALL show lost frames. The file SHALL have no sound. The station SHALL delete the file on request and at its next start.

Priority: S (Should) · Milestone: M9 · Ref: 19 §3.2 · Origin: change `camera-images`

#### Scenario: Record and replay
- **WHEN** the owner starts a recording in a camera session and downloads the file (`crates/oosst-station/tests/camera_images.rs`)
- **THEN** `tar` unpacks a complete dataset with each frame of the 10 s and `diagnostics.json`, and `replay` plays the folder without an error

#### Scenario: Size limit
- **WHEN** the frames of a recording have more bytes than the limit (`crates/oosst-station/src/recording/images_tests.rs`)
- **THEN** the recording ends before the first frame that does not fit, has each frame before it, and has `size_limit` true

#### Scenario: Refused recording
- **WHEN** the camera does not run, or a recording runs, and the owner starts a recording
- **THEN** the station answers 409, and the Diagnostics view shows the reason

#### Scenario: Deleted images
- **WHEN** the owner clicks "Delete the images" (`web/e2e/simulator.spec.ts`), or the station starts again
- **THEN** the station has no camera images

#### Scenario: Other roles
- **WHEN** a coach or a viewer requests a route of the camera images
- **THEN** the station answers 403
