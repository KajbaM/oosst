## MODIFIED Requirements

### Requirement: NFR-INST-003 Library and backups in one data directory (16-data-model-and-storage.md §2)
The station SHALL keep the library `oosst.db` and its `backups/` folder in one data directory (`16-data-model-and-storage.md` §2): on Linux `$XDG_DATA_HOME/oosst/`. The settings files SHALL be in the settings folder of the OS (on Linux `$XDG_CONFIG_HOME/oosst/`). Portable mode SHALL keep everything next to the executable.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station starts with `XDG_DATA_HOME` set to a folder and without `OOSST_HISTORY_PATH` (`crates/oosst-station/tests/calibration_wizard.rs`, `start_with_default_library` in `crates/oosst-station/tests/common/mod.rs`)
- **THEN** the library is `oosst/oosst.db` in that folder

#### Scenario: Backups are next to the library
- **WHEN** the station migrates the version-1 library fixture, and lists and prunes the backups of a library (`crates/oosst-station/src/history/tests.rs`, `crates/oosst-station/src/history/backups.rs`)
- **THEN** the migration writes `backups/pre-migration-v1.db` next to the library, the list has the automatic backup `backups/oosst-20261121T101500Z-auto.db` and the pre-migration copy with the kind `update`, and the prune keeps 7 automatic backups and every manual backup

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

#### Scenario: Update without room
- **WHEN** the disk has no room for the copy before the migration, and the folder has 4 automatic backups (`crates/oosst-station/src/history/backups.rs`)
- **THEN** the station deletes the oldest automatic backups until the copy has room, but keeps the newest one and every manual backup; when their size is not sufficient, it deletes none, does not start, and tells the needed and the free space

#### Scenario: Restore of an older backup
- **WHEN** a station that updated the library restores another backup of the older schema version (`crates/oosst-station/src/history/tests_v13.rs`)
- **THEN** the copy of the update does not change, and the owner can restore it too
