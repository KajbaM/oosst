## ADDED Requirements

### Requirement: FR-DATA-010 Log files of the station
The station SHALL write its log to files in the folder `logs` beside the library, also the lines from before it opens the library, an error that ends the start, and a panic. The files SHALL use 25 MB at most. A thread that logs SHALL NOT wait for the disk. The diagnostics SHALL show the lost lines and the last write error. The files SHALL NOT have the content of network messages.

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

#### Scenario: Content of network messages
- **WHEN** the log level is `debug` or `trace` and a network library logs a message at this level
- **THEN** the log files do not have this line

## MODIFIED Requirements

### Requirement: FR-DATA-008 Diagnostics bundle export
The owner SHALL download a diagnostics bundle: one JSON file with the station diagnostics, the about data (versions, licence), the app and camera settings and the last lines of the log.

Priority: S (Should) · Milestone: M9 · Ref: 14 §11 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the owner requests `GET /api/v1/diagnostics/bundle` (`crates/oosst-station/tests/about.rs`), or clicks "Download diagnostics bundle" in the Diagnostics view (`web/e2e/about.spec.ts`)
- **THEN** the download `oosst-diagnostics.json` has `schema` `oosst.diagnostics_bundle.v1`, the about data with the licence, the station diagnostics and the app settings; the route is an owner route

#### Scenario: Log lines
- **WHEN** the owner requests the bundle (`crates/oosst-station/tests/log_file.rs`)
- **THEN** its key `log` has the last lines of the log files, the oldest line first, and 512 KB at most
