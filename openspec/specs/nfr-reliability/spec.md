# NFR Reliability Specification

## Purpose
Reliability of the station: no lost shots, long sessions without degradation, device recovery, slow clients, refused imports and backups. Narrative: `docs/design/14-system-architecture.md` §10 and `docs/design/19-testing-and-quality.md` §2.7.

## Requirements

### Requirement: NFR-REL-001 No loss of an accepted shot on a crash
The station SHALL commit each accepted shot to the library before it sends `shot.created`, so a crash or a power loss after `shot.created` loses no shot. A crash SHALL lose at most 1 s of trace when each commit takes at most 100 ms, and else at most 1 s plus the time of the last two commits.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station process is killed with SIGKILL while a simulator session records, at three different moments of the flush cycle, and the station starts again after each kill
- **THEN** each interrupted session is `recovered`, each shot that the station published with `shot.created` is stored with the same `score_tenths`, the stored trace ends at most 1 s before the last published aim sample, each published sample inside the stored spans is stored with the same time and position, and `PRAGMA integrity_check` is `ok`

#### Scenario: Durable commits
- **WHEN** the station opens the library
- **THEN** it sets `PRAGMA journal_mode=WAL` and `PRAGMA synchronous=FULL`, and it publishes nothing of a command that the library did not commit

#### Scenario: Crash during a slow commit
- **WHEN** another connection holds the write lock of the library, and the station process is killed with SIGKILL 2 s after the start of the commit that waits for the lock, and the station starts again
- **THEN** each shot that the station published with `shot.created` is stored with the same `score_tenths`, the stored trace ends at most 1 s plus the time of the last two commits before the last published aim sample, and `PRAGMA integrity_check` is `ok`

#### Scenario: A failed write with later changes
- **WHEN** a write is in progress, the station records a shot, and then the write fails
- **THEN** the shot command fails with "History write failed", the station publishes no `shot.created` for the shot, the session goes to `paused`, and the next write stores the trace samples of the failed write and the later samples

#### Scenario: Random commands and crashes each night
- **WHEN** the Nightly sends random correct commands on the shots of live and of stored sessions to 3 stations, and some answers come together with a SIGKILL of the station (`tools/random/kinds/sessions.mjs`, `docs/design/19-testing-and-quality.md` §2.9)
- **THEN** after each step the totals are the sum of the shots, the library has the live state, and the History list and the Progress page show the result of the session; a recompute, a refused command and a SIGKILL change no shot and no total

#### Scenario: Power cut
- **WHEN** the power of the computer fails at the arrival of `shot.created`, up to 1.7 s after it, or at the answer to a settings change (`tools/vm/power-cut.mjs`: QEMU is killed with SIGKILL), and the computer and the station start again
- **THEN** the session is `recovered`, each published shot is stored with the same `score_tenths`, the trace loses at most 1 s plus the time of the last two commits, the changed setting has its new value, and `PRAGMA integrity_check` is `ok`

### Requirement: NFR-REL-002 Two-hour soak without degradation
A simulated camera session of 2 hours at 250 fps with 2 connected clients SHALL show no degradation: resident memory growth below 50 MB after a warm-up of 600 s, no pipeline drop, no accumulating aim latency, and no gap for the clients (`19-testing-and-quality.md` §2.7). The warm-up lets the bounded replay rings of the hub fill (docs/17 §3.3).

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the ignored test `nfr_rel_002_soak_memory_drops_and_latency_stay_bounded` runs in release mode on the idle development host with `OOSST_SOAK_SECONDS` 7200, on `basic_ap10.json` at 250 fps with 2 WebSocket clients (the release reference, `RELEASING.md`)
- **THEN** the resident memory at the end is less than 50 MB above the value after the 600 s warm-up, `camera.performance.pipeline_drops_since_station_start` is 0 (the drops of all starts of the camera pipeline, also before the reconnect of the scenario), the aim latency p95 at the end is at most the larger of 1.1 × the p95 at 60 s and the p95 at 60 s + 1 ms, and each client receives more than 50 aim messages per second and no `gap` message

#### Scenario: The drift limit has a floor of 1 ms
- **WHEN** the aim latency p95 is 2.33 ms at 60 s and 2.56 ms at the end of the soak
- **THEN** the drift check passes, because the limit is 3.33 ms (the p95 at 60 s + 1 ms is larger than 1.1 × 2.33 ms)

#### Scenario: The ring fill is not growth
- **WHEN** the resident memory grows by 10 MB in the first 600 s while the replay rings fill, and by 30 MB from 600 s to the end of the 2 h soak
- **THEN** the memory check passes, because the growth after the warm-up is 30 MB

#### Scenario: A short manual soak still measures growth
- **WHEN** a developer runs the soak with `OOSST_SOAK_SECONDS` 600
- **THEN** the memory start value is read after 150 s (a quarter of the soak), and the latency start value after 60 s

#### Scenario: Actor work does not grow with the session
- **WHEN** the ignored actor load test `nfr_rel_002_actor_load_at_900_shots` runs in release mode a recording camera session at 250 fps with a shot every 8 s, up to 900 shots
- **THEN** at 900 shots the p50 time of a shot is at most 2 ms and the p50 time of the work of the session actor in a write after a change (its start step and its end step, without the wait for the History writer) is at most 15 ms, the p50 time of each other step of the session actor (a camera sample, a periodic write and `publish_state`) is at most 2 × its p50 time at 100 shots, and the metric values of each shot are equal to a recompute of the stored session

#### Scenario: The disk time is not work of the actor
- **WHEN** the History writer needs 500 ms for the commit of a write after a change
- **THEN** the actor load test does not count the 500 ms as work of the actor, and it prints the time of the whole write and of its phases (statements, commit and checkpoint)

#### Scenario: A full write does not rewrite the shot list
- **WHEN** the ignored actor load test `nfr_rel_002_actor_load_at_900_shots` reaches 900 shots
- **THEN** the session row text of the last full write (`history.snapshot_json_bytes`) is at most 25 % of the JSON text of the whole session snapshot, the full write writes only the shot rows of the shots that changed since the last write, and a read of the stored session gives a snapshot equal to the snapshot of the actor

#### Scenario: Nightly soak at a lower frame rate
- **WHEN** the nightly workflow runs the same test with `OOSST_SOAK_SECONDS` 7200 and `OOSST_SOAK_FPS` 100, because its 4 vCPU runner cannot render the simulated camera at 250 fps
- **THEN** the same memory, drop, drift and client checks apply, the aim latency limit is 25 ms plus one frame period (35 ms at 100 fps, NFR-LAT-001), and a failed check fails the nightly run

### Requirement: NFR-REL-003 Camera and microphone disconnects are detected within 1 s
The station SHALL detect a camera or microphone disconnect within 1 s of the last data and SHALL recover the device as FR-CAP-008 specifies. FR-CAP-008 gives the full behaviour; this requirement keeps the reliability scenarios.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the simulator injects a camera disconnect of 3 s during a camera session, after the user set the camera control Brightness to 200
- **THEN** `camera.link.status` of `GET /api/v1/diagnostics` is `lost` with `last_detection_ms` at most 1000 and a `last_error` that contains "disconnected", then `connected` with `recoveries` 1, and Brightness is 200 again

#### Scenario: Microphone disconnect
- **WHEN** the simulator injects a microphone disconnect of 3 s
- **THEN** `audio.link.status` is `lost` with `last_detection_ms` at most 1000, `audio.running` is false with an error that starts with "Microphone lost", and then the station runs the same microphone again with `recoveries` 1

#### Scenario: Stalled microphone
- **WHEN** the microphone delivers no audio for 2 s without an error
- **THEN** the station marks it `lost` after 500 ms to 1000 ms with "Microphone lost: no audio for 500 ms", recovers it, and the session stays running through all faults

#### Scenario: Random faults each night
- **WHEN** the Nightly stops the simulated camera and microphone for random times of up to 4 s, stops the station for up to 1.5 s, drops up to 1 s of sound and adds sounds of a neighbour, in camera sessions of three stations (`tools/random/kinds/devices.mjs`, `docs/design/19-testing-and-quality.md` §2.9)
- **THEN** the station finds each shot that is not in a fault or in its recovery time (3 s after the loss of a device, 0.5 s after a stall, 0.05 s after lost sound), no other sound becomes a shot, and each position is within 1.5 mm of the true aim

### Requirement: NFR-REL-004 Isolation of slow or disconnected clients
The station SHALL send each client from its own bounded queue. A slow or disconnected client SHALL NOT block the pipeline or delay the other clients. The station SHALL report each loss to a client with an explicit `gap` message.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** one client does not read while the hub ingests 1000 aim samples and a shot, with a client queue of 4096 bytes
- **THEN** the other client receives `seq` 1 to 1000 and the shot without a gap, and the slow client receives `gap` with `reason` `slow_client`, `from_seq` 1 and the `dropped` count, then the newest aim samples and the shot

#### Scenario: Drops are counted
- **WHEN** the station drops messages of a slow client
- **THEN** `dropped_events` and the `dropped` value of that client in the hub diagnostics are equal to the dropped count

#### Scenario: Hub lag
- **WHEN** the hub loses messages before it can number them
- **THEN** it reserves a `seq` for the loss and sends each client `gap` with `reason` `hub_lagged` and the lost count

#### Scenario: Disconnected client
- **WHEN** a browser client is offline for 5 s and connects again (E2E-03)
- **THEN** it receives contiguous aim sequences without a gap, or an explicit `gap` with `reason` `expired` when the replay buffer no longer holds the missed messages

### Requirement: NFR-REL-005 Transactional import
The station SHALL check an imported file completely before it writes, SHALL refuse a corrupted or incompatible file with a message that says why, and SHALL leave the library and the settings unchanged after a refusal.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user imports a session file that is not a database, an OOSST file without a session, or a file of a newer schema version with `POST /api/v1/history/import`
- **THEN** the station answers 400 `invalid_args` with a message that starts with "Refused session file: " (for the newer file it tells the user to install a newer station), and the session list does not change

#### Scenario: Session import is one transaction
- **WHEN** the station accepts a session file
- **THEN** it copies the session and all its rows in one transaction

#### Scenario: Invalid settings file
- **WHEN** the user imports a settings file with an invalid setting and an invalid preset, or with an unknown `schema`
- **THEN** the station answers 400 `invalid_args` with each problem in `details.problems` (with the prefix `settings:`, `presets[0]:` or `schema:`), and the settings and the custom presets do not change

### Requirement: NFR-REL-006 Automatic daily database backup
The station SHALL write and prune the automatic backups of the library as FR-DATA-006 specifies (each day; the newest `storage.backups_keep` are kept, default 7), and SHALL let the owner restore a backup from the Data page.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station starts, or it runs on a day that has no automatic backup
- **THEN** it writes `backups/oosst-<UTC stamp>-auto.db` next to the library with `VACUUM INTO` within one hour, and logs a failed backup and tries again in the next hourly check

#### Scenario: Seven automatic backups
- **WHEN** the backup folder has 9 automatic backups and 1 manual backup, and `storage.backups_keep` has its default 7
- **THEN** the prune deletes the 2 oldest automatic backups and keeps the manual backup

#### Scenario: Restore through the UI
- **WHEN** the owner selects "Restore the backup of …" on the Data page and confirms the restore while no session is open
- **THEN** the station writes a safety backup, the library has the content of the backup, and the page shows "The backup is restored."

#### Scenario: Restore refused
- **WHEN** a session is open, or the backup name is not a backup of the list (for example `../oosst.db`)
- **THEN** the station answers 409, or 404, and the library does not change

### Requirement: NFR-REL-007 An error of one part of the page stops only this part
An error of the UI in one view SHALL NOT remove the top bar and the other views. In the Live view, an error of the target, the graphs or the side panel SHALL NOT remove the session controls. The part with the error SHALL show the error text and a control that draws the part again.

Priority: S (Should) · Milestone: - · Ref: 13 §11

#### Scenario: Error in one view
- **WHEN** History gets an answer that it cannot draw (`web/e2e/ui.spec.ts`)
- **THEN** History shows "This part of the page has an error.", and the user can open the Live view

#### Scenario: Error in the Live graphs
- **WHEN** the graphs of the Live view have an error (`web/e2e/ui.spec.ts`)
- **THEN** the target, the shot table and the session controls stay on the page

#### Scenario: Error outside the parts
- **WHEN** the page itself has an error
- **THEN** the page shows the error and the button "Load the page again"

### Requirement: NFR-REL-008 A slow camera does not stop the station
A camera driver call of an API request SHALL NOT run on a worker of the async runtime. While a camera does not answer, the station SHALL answer the other requests and SHALL continue the live streams. A mode change, a control change, a scale lock and a zero change SHALL be stored also when the client leaves before the answer.

Priority: M (Must) · Milestone: - · Ref: 14 §8.1

#### Scenario: More camera requests than workers
- **WHEN** the simulated camera needs 1.5 s for each answer (`camera.answer_ms`), and 6 clients at the same time read the camera list, the modes or the controls, select the camera, write a control or check the target (`crates/oosst-station/tests/slow_camera.rs`)
- **THEN** each camera request gets its answer, and `GET /api/v1/info` answers in less than 700 ms during that time

#### Scenario: The client leaves before the answer
- **WHEN** the request of a mode change, a control change or a scale lock ends before the camera answers (`crates/oosst-station/src/main.rs`)
- **THEN** the change continues, and the station stores it

#### Scenario: The client leaves before the answer of a zero change
- **WHEN** a client sends `POST /api/v1/session/zero` during a camera session and leaves before the answer (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the session, the camera calibration and the calibration version all get the new zero

### Requirement: NFR-REL-009 A power cut does not damage the settings
The station SHALL replace a settings file, the station list or the tokens of the hub only with a file whose data is on the disk. When the station cannot read such a file at the start, it SHALL start with the default values, SHALL show the reason for a settings file, and SHALL accept the next save. That save SHALL keep the damaged file as `<name>.damaged.json`.

Priority: M (Must) · Milestone: - · Ref: 14 §10

#### Scenario: Damaged camera settings
- **WHEN** the camera settings file is empty, has only zeros or is not complete, the station starts, and a client changes a trace setting (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** the station stores the change, `station-settings.v1.damaged.json` has the content of the damaged file, and the next start reads the settings without an error

#### Scenario: Damaged app settings or hub tokens
- **WHEN** the app settings file or the token file of the hub is damaged, and the station saves a new value (`crates/oosst-station/src/app_settings.rs`, `crates/oosst-station/src/hub_pairing.rs`)
- **THEN** the station stores the value and keeps the damaged file

#### Scenario: A write that fails
- **WHEN** the station cannot write the temporary file (`crates/oosst-station/src/stored_file.rs`)
- **THEN** the save fails with an error, and the former file and the values in use do not change

#### Scenario: Slow disk
- **WHEN** the disk does not answer during a save of the camera settings (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** the vision thread reads the former settings without a wait

#### Scenario: Equal settings
- **WHEN** the station saves camera settings that are equal to the stored settings (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** the station does not write the file, and it writes the file again when the file is absent or damaged

### Requirement: NFR-REL-010 The user can restore a damaged library
When the library does not open, or when its file is empty and a good backup or WAL content exists, the station SHALL stop without a change of the library. The message SHALL name the library, the reason and what to do. `oosst-station restore-library` SHALL put the newest good backup in its place and SHALL keep the damaged library with its WAL file. It SHALL change nothing for a good library, for a library in use, or without a good backup.

Priority: M (Must) · Milestone: - · Ref: 16 §8

#### Scenario: Library with a damaged header
- **WHEN** the start of the library file has no valid content, the newest backup is damaged and an older backup is good, and the user runs `restore-library` (`crates/oosst-station/src/history/tests_repair.rs`)
- **THEN** the library has the sessions of the older backup, `oosst.damaged-1.db` has the content of the damaged library, and its WAL file is beside it

#### Scenario: Paired devices
- **WHEN** the owner revoked a device after the backup, and a page of the session table is damaged
- **THEN** the other devices stay paired, and the revoked device stays revoked; when the list of the devices is not readable, no device is paired and the command says so

#### Scenario: Command refused
- **WHEN** the library is good, the station runs, or no good backup exists
- **THEN** the command ends with an error that gives the reason, and no file changes

#### Scenario: Message at the start
- **WHEN** the station starts with a damaged library
- **THEN** it stops with a message that has the path of the library, the time of the newest good backup and the command `oosst-station restore-library`

#### Scenario: Empty library file
- **WHEN** the library file has 0 bytes and no WAL content, for example after a power cut, and the station starts (`crates/oosst-station/src/history/tests_repair.rs`)
- **THEN** with a good backup the station stops with the message of a damaged library, and `restore-library` puts the backup in its place; without a backup the station starts with a new library

#### Scenario: Empty library file with a WAL file
- **WHEN** the library file has 0 bytes, its WAL file has content, and the station starts (`crates/oosst-station/src/history/tests_repair.rs`)
- **THEN** the station stops with the message of a damaged library, with and without a good backup, the WAL file does not change, and `restore-library` puts the backup in its place and keeps the WAL file beside `oosst.damaged-1.db`

### Requirement: NFR-REL-011 Recovery from a failed write of the library
After a failed write of the library, the station SHALL pause the session and SHALL keep the recorded samples for the next write. It SHALL start at most one automatic write per second until a write is good. The UI SHALL show the storage error until the next good write, and the diagnostics SHALL keep the number of failed writes. The log SHALL have one line for the start and one for the end of the problem.

Priority: M (Must) · Milestone: - · Ref: 14 §10

#### Scenario: Disk stays full
- **WHEN** a write fails, the camera sends 100 samples per second, and the next writes fail too (`crates/oosst-station/src/session_actor/tests_outbox.rs`)
- **THEN** the clients get one error for each try, with one try per second, and the session is `paused`

#### Scenario: Space again
- **WHEN** the next write is good
- **THEN** the library has the samples of the failed write, `history.problem` of `GET /api/v1/diagnostics` is `null`, `history.errors` keeps its count, and the storage banner goes away (`web/e2e/ui.spec.ts`)

#### Scenario: Refused command
- **WHEN** the owner restores a damaged backup and the station refuses it
- **THEN** the answer of the command has the reason, and the storage banner does not show

### Requirement: NFR-REL-012 A stop request of the operating system closes the library
The station SHALL stop as it does for Quit when the operating system asks it to stop: it commits the open session, closes the library and ends with exit code 0. On Linux the requests are `SIGTERM` and `SIGHUP`. On Windows they are Ctrl-Break, the close of the console window, and, with the tray icon, the logout and the shutdown. The station SHALL ignore `SIGHUP` when its parent process set it to ignored.

Priority: M (Must) · Milestone: - · Ref: 14 §10

#### Scenario: Signal on Linux
- **WHEN** a session runs, the reader of the console output is gone, and the station gets `SIGTERM` or `SIGHUP` (`crates/oosst-station/tests/orderly_stop.rs`)
- **THEN** the station ends with exit code 0, and no `oosst.db-wal` file stays beside the library

#### Scenario: Station without its terminal
- **WHEN** `nohup` started the station and the station gets `SIGHUP`
- **THEN** the station continues and the session stays `running`

#### Scenario: Console event on Windows
- **WHEN** a session runs and the station gets Ctrl-Break
- **THEN** the station ends with exit code 0, and no `oosst.db-wal` file stays beside the library

#### Scenario: Logout from Windows
- **WHEN** the tray window gets `WM_ENDSESSION` (`crates/oosst-station/src/tray/win32.rs`)
- **THEN** the window deletes the icon and starts the Quit action, and it waits at most 10 s for the end of the station; a cancelled logout changes nothing

#### Scenario: Camera that does not answer
- **WHEN** a camera request waits 60 s for its answer and the station gets `SIGTERM`
- **THEN** the library closes, and the station ends at most 2 s later without the answer of the camera

### Requirement: NFR-REL-013 One station for each library
While a station has a library open, a second start with this library SHALL NOT open it. The second start SHALL open the browser at a running station of the same version and end with exit code 0. Without a browser (`--no-open`), it SHALL end with an error that has the address of the running station. A start SHALL wait up to 15 s for a station that starts or stops. After a crash of the station, the next start SHALL open the library.

Priority: M (Must) · Milestone: - · Ref: 14 §10

#### Scenario: Second start by a user
- **WHEN** a session runs, and the user starts OOSST again (`crates/oosst-station/tests/one_station.rs`)
- **THEN** the page of the running station opens, the second process ends with exit code 0, and the session stays `running`

#### Scenario: Second start by a service
- **WHEN** a station runs and a second one starts with `--no-open` and the same library
- **THEN** it ends with exit code 1 and the message "OOSST runs already at http://127.0.0.1:<port>/"

#### Scenario: Start directly after Quit
- **WHEN** the first station closes its library while the second start waits (`crates/oosst-station/src/library_lock.rs`)
- **THEN** the second start gets the library

#### Scenario: Start after a crash
- **WHEN** the station process is killed with SIGKILL and the station starts again (`crates/oosst-station/tests/crash_recovery.rs`)
- **THEN** the station opens the library at once

#### Scenario: Start after an update
- **WHEN** the user installs another version, does not stop the running station, and starts OOSST (`crates/oosst-station/tests/one_station.rs`)
- **THEN** the page of NFR-INST-011 tells which version still runs, has a link to it, and tells how to stop it; the running station does not change

### Requirement: NFR-REL-014 The recording stops before the disk is full
The station SHALL pause a running session when the room is below 64 MB, and SHALL refuse a new session, a start, a resume and an import until the room is 96 MB. Room is the free space of the disk and the pages in the library without data. The end of a session, deletes and settings changes SHALL stay possible. A copy of the library SHALL NOT start without room for the copy and 64 MB.

Priority: M (Must) · Milestone: - · Ref: 14 §10

#### Scenario: Disk almost full
- **WHEN** a session runs and the room falls to 63 MB (`crates/oosst-station/src/session_actor/tests_outbox.rs`)
- **THEN** the session is `paused` with all samples stored, the clients get one error "The disk is almost full: 63 MB free", and `history.problem` of `GET /api/v1/diagnostics` has the same text

#### Scenario: Room again
- **WHEN** the user resumes the session with 95 MB of room, and then with 96 MB
- **THEN** the station refuses the first try with `storage_error`, and the second try gives a running session and no `history.problem`

#### Scenario: End without room
- **WHEN** the room is 10 MB and the user ends the paused session
- **THEN** the session is `ended` in the library, and the station refuses the next new session

#### Scenario: Deleted sessions give room
- **WHEN** the disk has 60 MB free and the user deletes sessions with 39 MB (`crates/oosst-station/src/history/room.rs`)
- **THEN** the station records again, because the library uses these pages again

#### Scenario: Copy of the library
- **WHEN** a library with 10 MB of data needs a backup and the disk has less than 74 MB free
- **THEN** no copy starts, and the error tells the needed and the free space

#### Scenario: Full disk at the start
- **WHEN** the station starts with less than 8 MB free, and the folder has 4 automatic backups
- **THEN** it deletes the oldest automatic backups until 64 MB are free, but keeps the newest one, and starts; without room after that, the message says that the disk is full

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

### Requirement: NFR-REL-015 A change finishes when the client leaves
The station SHALL finish each accepted request that changes data, settings or devices, also when the client closes the connection before the answer. A stored value and the value in use SHALL agree after such a request. A defect in one change request SHALL give 500 `internal` and SHALL NOT stop the station.

Priority: M (Must) · Milestone: - · Ref: 17 §4

#### Scenario: The client leaves during a settings change
- **WHEN** a client sends `PATCH /api/v1/settings/app` and closes the connection at the first wait of the request (`crates/oosst-station/src/change_task_tests.rs`)
- **THEN** the settings file and the camera path have the new value

#### Scenario: The client leaves during the owner claim
- **WHEN** a client sends `POST /api/v1/pairing/claim` to a `--headless` station and closes the connection while the station stores the owner (`crates/oosst-station/src/change_task_tests.rs`)
- **THEN** the owner is stored, and the claim is not reserved: after the removal of this owner, the claim is open again

#### Scenario: A request has a defect
- **WHEN** the handler of a change request panics (`crates/oosst-station/src/change_task_tests.rs`)
- **THEN** the client gets 500 with the JSON error body of docs/17 and the code `internal`

#### Scenario: Random input each night
- **WHEN** the Nightly sends random requests, live messages, session files and clicks to a station and a hub, each kind for 5 minutes with a new seed on Ubuntu, and each kind without a browser also on Windows (`tools/random/run.mjs`, `docs/design/19-testing-and-quality.md` §2.9)
- **THEN** no station ends or has an internal error, each refusal has an error code, each page shows the state of its station, and the hub has the sessions of its lanes; else the job fails and keeps the seed, the actions and the logs

### Requirement: NFR-REL-016 One device cannot use up the station
The station SHALL accept at most 64 open connections (160 on a hub) from one LAN address and 512 from all LAN addresses, SHALL count each connection that it closes for this reason, and SHALL have no limit for a loopback peer. It SHALL end the connection of a device that does not answer for 60 s. It SHALL run at most 32 camera previews, 24 of them for LAN addresses and 8 for one LAN address. A WebSocket message of a client SHALL have at most 256 KiB.

Priority: M (Must) · Milestone: - · Ref: 14 §9

#### Scenario: Too many connections from one address
- **WHEN** one LAN address has 64 open connections and opens one more (`crates/oosst-station/src/connections.rs`)
- **THEN** the station closes the new connection, another address and a loopback peer can connect, and a closed connection gives its place back

#### Scenario: Too many connections from many addresses
- **WHEN** 512 LAN addresses have one open connection each
- **THEN** the station closes the next connection of a LAN address, and a loopback peer can connect 512 times

#### Scenario: A device disappears
- **WHEN** a device leaves the network without the end of its connection
- **THEN** the connection has a keepalive and, on Linux, a user timeout of 60 s, so the system ends it

#### Scenario: Too many previews
- **WHEN** 32 camera previews run and a client opens one more (`crates/oosst-station/src/connection_limit_tests.rs`)
- **THEN** the client gets 503 `unavailable` with a text that tells to close a preview, and after the end of one preview the next request gets the preview

#### Scenario: One device opens many previews
- **WHEN** one LAN address has 8 camera previews and opens one more (`crates/oosst-station/src/connection_limit_tests.rs`)
- **THEN** the client gets 503 `unavailable`, and another address and the browser at the station get a preview

#### Scenario: A WebSocket message above the limit
- **WHEN** a client sends a text message of 256 KiB + 1 byte (`crates/oosst-station/src/connection_limit_tests.rs`)
- **THEN** the station closes this connection, and the other clients keep their streams

### Requirement: NFR-REL-018 Pictures come back after a loss of the canvas
When the browser gives an empty canvas back (event `contextrestored`), the UI SHALL draw each target, chart and preview again from its data, without an action of the user. The UI SHALL NOT use a cached layer from before the loss.

Priority: S (Should) · Milestone: - · Origin: `canvas-restore`

#### Scenario: History after a loss of all canvases
- **WHEN** all canvases of the History view are empty and the browser sends `contextrestored` (`web/e2e/scopeGraphs.spec.ts`)
- **THEN** the target and each chart have the same pixels as before

#### Scenario: Loss of a cached layer
- **WHEN** the browser sends `contextrestored` for a layer that is not in the page (`web/src/canvasRestore.test.tsx`)
- **THEN** each picture draws again

### Requirement: NFR-REL-019 The computer stays awake during a session
While a session runs, and for 10 minutes after it, the station SHALL ask the operating system to keep the computer and its screen awake. The operating system SHALL be able to remove the request when the station ends, also after a crash. The station SHALL NOT ask with simulated devices or as a hub. A refused request SHALL NOT stop the session, and the station SHALL log it.

Priority: S (Should) · Milestone: - · Ref: 14 §10

#### Scenario: Pause and end
- **WHEN** a session runs for more than an hour, and then has a pause or ends (`crates/oosst-station/src/keep_awake.rs`)
- **THEN** the station keeps its request for 10 minutes more, and then removes it

#### Scenario: Linux desktop
- **WHEN** a session starts on a Linux desktop
- **THEN** the station calls `Inhibit` of `org.freedesktop.ScreenSaver` on the session bus one time, and keeps the connection open until the request ends

#### Scenario: Windows
- **WHEN** a session starts on Windows
- **THEN** Windows accepts the request of `SetThreadExecutionState` for the system and the display

#### Scenario: Refused request
- **WHEN** the computer has no desktop, or the desktop refuses the request
- **THEN** the session runs, the log has one message, and the station asks again only when a session starts or continues

### Requirement: NFR-REL-020 A sleep of the computer pauses the session
When the computer slept while a session was running, the station SHALL pause the session from the last session time before the sleep, and SHALL tell the reason to the clients. The station SHALL measure the sleep with the clocks of the operating system, so that a busy computer is not a sleep. A session that does not run SHALL NOT change.

Priority: S (Should) · Milestone: - · Ref: 14 §10

#### Scenario: Closed lid in a timed phase
- **WHEN** a session is in a phase of 4 s for 1 s, the computer sleeps for 60 s, and the user resumes the session (`crates/oosst-station/src/session_actor/tests_sleep.rs`)
- **THEN** the session was paused with one message, and the phase has 3 s left, on a system where the session clock continues during the sleep and on a system where it stops

#### Scenario: Sleep without a running session
- **WHEN** the computer sleeps during a pause of the session or after its end
- **THEN** the state of the session does not change, and the clients get no message

#### Scenario: Busy computer
- **WHEN** the station gets no processor time for some seconds, but the computer does not sleep (`crates/oosst-station/src/sleep_clock.rs`)
- **THEN** the session is not paused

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

### Requirement: NFR-REL-023 A slow disk loses no shot
While the disk does not answer for up to 60 s, the station SHALL continue to record: it SHALL keep each camera sample, decide each sound in its time, and store all shots when the disk answers. It SHALL publish a shot only after its commit (NFR-REL-001). When a write takes longer than 3 s, the station SHALL tell the clients one time that the disk is slow.

Priority: M (Must) · Milestone: M9 · Ref: 14 §5.2, ADR-025

#### Scenario: Disk without an answer
- **WHEN** a write of a running camera session takes more than 10 s, and a shot comes in this time (`nfr_rel_023_a_disk_without_an_answer_loses_no_shot`)
- **THEN** all camera samples go to the clients, the clients get one message about the slow disk, and the shot is stored after the write

#### Scenario: Next shot before the commit
- **WHEN** a second sound comes while the commit of the first shot is not done (`nfr_lat_001_decider_does_not_wait_for_the_shot_answer`)
- **THEN** the station decides the second sound at once with its own camera samples, and it publishes both decisions in their order after the commit

#### Scenario: Many reads during a slow write
- **WHEN** 74 requests read the session during one write (`nfr_rel_023_reads_of_the_session_do_not_stop_the_input`)
- **THEN** the camera samples continue, and the last 10 requests get 503

#### Scenario: Another program locks the library
- **WHEN** another program holds the write lock of the library for less than 60 s
- **THEN** the write waits, the session does not pause, and no shot is lost

### Requirement: NFR-REL-022 One bad value does not reset the settings
When the station refuses a value of the app settings file or of the current equipment profile, it SHALL use the other values and the default of the refused setting. It SHALL show the name of the setting and the reason, and SHALL write them to the log. The next save SHALL keep the former file as `<name>.damaged.json`.

Priority: S (Should) · Milestone: M9 · Ref: 14 §10

#### Scenario: A value of a different version
- **WHEN** the file has a lane number, an unknown setting and a value outside its limits, and the station starts (`crates/oosst-station/src/app_settings.rs`)
- **THEN** the lane number applies, the message names the two refused settings, and the next start after a save has no message

#### Scenario: Two values with a common limit
- **WHEN** the file has a refused value, and the smallest and the largest disc size are valid only together (`crates/oosst-core/src/settings/recover.rs`)
- **THEN** the two disc sizes apply

#### Scenario: A value of the equipment profile
- **WHEN** the current equipment profile has an unknown setting, a threshold and control values of the camera, and the station starts (`crates/oosst-station/tests/equipment_api.rs`)
- **THEN** the profile is current, its threshold applies, and the message names the unknown setting until the next change of the profile
