# NFR Installability Specification

## Purpose
Installation of the station: the download per OS, the browser start, the data directory, updates and Linux device permissions. Narrative: `docs/design/16-data-model-and-storage.md` §2 and `docs/design/14-system-architecture.md` §13.

## Requirements

### Requirement: NFR-INST-001 One download per OS
Each supported OS SHALL have one download that runs the station. The portable variant SHALL run without admin rights. The station SHALL need no runtime dependency other than a browser.

Priority: M (Must) · Milestone: - · Ref: 15, 16 §2 · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `cargo xtask package linux` builds the Linux artifacts (`xtask/src/package.rs`; `nfr_inst_007_debian_metadata`, `nfr_port_001_deb_needs_glibc_2_35_only`)
- **THEN** `oosst-<version>-linux-x86_64.tar.gz` holds the one station executable (the UI is embedded), the licences, the docs and the desktop file, and the deb depends only on `libc6 (>= 2.35)`

#### Scenario: Portable mode needs no admin rights
- **WHEN** a file named `portable` is beside the executable, or the user starts it with `--portable` (`crates/oosst-station/src/locations.rs`, `nfr_inst_007_flag_or_marker_file_is_the_full_portable_mode`)
- **THEN** the settings and the library go to `data/` beside the executable, and the station writes no system folder

#### Scenario: Windows download
- **WHEN** a user downloads the Windows zip and starts the executable without admin rights
- **THEN** the station starts and the browser opens the UI (not built: `windows-support`, `distribution-packaging` 3.1)

### Requirement: NFR-INST-002 Starting the app opens the UI in the default browser automatically
The station SHALL open its local URL in the default browser when it is ready, unless `--no-open` is given, and SHALL print the URL on the console.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user starts `oosst-station` without options
- **THEN** the options have `open_browser` true (the schema default of `station.open_browser`), the station prints `OOSST station ready at http://127.0.0.1:<port>/ (listening on <address>)`, and it opens that URL with `xdg-open` on Linux

#### Scenario: No browser
- **WHEN** the user starts the station with `--no-open`, or the browser does not open
- **THEN** the station does not open a browser, or it logs a warning that tells the user to open the URL manually, and it still serves the UI

#### Scenario: Tray indicator
- **WHEN** the station runs on a Linux desktop with a status tray
- **THEN** a tray icon shows the station state and gives Open UI and Quit actions

### Requirement: NFR-INST-003 All data lives in one data directory (16-data-model-and-storage.md §2)
The station SHALL keep all its data in one data directory (`16-data-model-and-storage.md` §2): on Linux `$XDG_DATA_HOME/oosst/`, with the library `oosst.db` and the `backups/` folder next to it. Portable mode SHALL keep everything next to the executable.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station starts with `XDG_DATA_HOME` set to a folder and without `OOSST_HISTORY_PATH` (`crates/oosst-station/tests/calibration_wizard.rs`, `start_with_default_library` in `crates/oosst-station/tests/common/mod.rs`)
- **THEN** the library is `oosst/oosst.db` in that folder

#### Scenario: Backups are next to the library
- **WHEN** the station migrates the version-1 library fixture, and lists and prunes the backups of a library (`crates/oosst-station/src/history/tests.rs`, `crates/oosst-station/src/history/backups.rs`)
- **THEN** the migration writes `backups/pre-migration-v1.db` next to the library, the list has the automatic backup `backups/oosst-20261121T101500Z-auto.db` and not the pre-migration copy, and the prune keeps 7 automatic backups and every manual backup

#### Scenario: Portable mode and library folder
- **WHEN** the station starts with `--portable`, then with `station.data_dir` set, then with `station.portable` true (`crates/oosst-station/tests/locations.rs`)
- **THEN** `--portable` keeps the settings and the library in `data/` beside the executable and writes nothing to the OS folders; `station.data_dir` puts the library in that folder; `station.portable` puts only the library in `data/` beside the executable

### Requirement: NFR-INST-004 Updates are manual (download new version)
The station SHALL have no automatic update function: the user installs a new version. A new version SHALL back up and migrate an older library automatically when it opens it.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a new station version opens a library of an older schema version
- **THEN** it writes `backups/pre-migration-v<old>.db` next to the library before the first migration, then it runs each migration in one transaction with its `user_version` change, and the stored sessions stay readable

#### Scenario: Older station and newer library
- **WHEN** a station opens a library with a schema version above its latest version
- **THEN** it refuses the library with "Install a newer station. No changes made", and the file does not change

### Requirement: NFR-INST-005 Linux
On Linux the station SHALL check if the user is a member of the `video` and `audio` groups, and SHALL show the missing groups with the command that adds them.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station process on Linux is not a member of the `video` and `audio` groups of `/etc/group`
- **THEN** `station.permissions` of `GET /api/v1/diagnostics` has `missing` `["video", "audio"]` and the hint "Join the groups with `sudo usermod -aG video,audio <user>`, then log out and log in again.", the station logs the hint at start, and the Diagnostics view shows it

#### Scenario: No missing group
- **WHEN** the process is a member of both groups, or the system has no group of that name
- **THEN** the check has no hint, and a group that the system does not have has the value `null`
