## MODIFIED Requirements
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
