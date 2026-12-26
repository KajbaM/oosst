## ADDED Requirements
### Requirement: NFR-INST-011 A failed start shows its reason in the browser
When the station would open the browser and its start fails, it SHALL open a page with the error and the path of the log file. For a damaged library with a good backup, the page SHALL have a button that restores the backup (NFR-REL-010) and starts the station again with the same options. Another web site SHALL NOT be able to start the restore. A start in a Linux terminal shows the error only there.

Priority: S (Should) · Milestone: - · Ref: 14 §10

#### Scenario: Start from an icon
- **WHEN** the station starts without a terminal and its library is damaged (`crates/oosst-station/tests/one_station.rs`)
- **THEN** the browser opens a page with the title "OOSST did not start" and the text of the error, and the program ends with exit code 1

#### Scenario: Restore button
- **WHEN** the library is damaged, a good backup exists, and the user clicks "Use the backup from <time>" (`crates/oosst-station/tests/one_station.rs`)
- **THEN** the library has the sessions of the backup, the damaged library stays as `oosst.damaged-1.db`, and the station starts again with the same options

#### Scenario: Other web site
- **WHEN** a request has another host name or a wrong token (`crates/oosst-station/src/start_error_page.rs`)
- **THEN** the answer has the status 404, and the library does not change

#### Scenario: Used port
- **WHEN** another program uses the port of the option `--port` (`crates/oosst-station/src/network.rs`)
- **THEN** the error names the port and tells the user to select another port with `--port`

#### Scenario: Restore that fails
- **WHEN** the restore cannot move a file of the library (`crates/oosst-station/src/history/tests_repair.rs`)
- **THEN** all files of the library have their old names again, the page shows the reason, and the user can click the button again

#### Scenario: Power cut in a restore
- **WHEN** the power fails after the damaged library got its new name, and before the backup got the name of the library
- **THEN** the next start puts the backup in place, and does not make an empty library
