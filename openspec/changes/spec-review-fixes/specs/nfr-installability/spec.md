## MODIFIED Requirements

### Requirement: NFR-INST-003 Library and backups in one data directory (16-data-model-and-storage.md §2)
The station SHALL keep the library `oosst.db` and its `backups/` folder in one data directory (`16-data-model-and-storage.md` §2): on Linux `$XDG_DATA_HOME/oosst/`. The settings files SHALL be in the settings folder of the OS (on Linux `$XDG_CONFIG_HOME/oosst/`). Portable mode SHALL keep everything next to the executable.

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

## RENAMED Requirements

- FROM: `### Requirement: NFR-INST-003 All data lives in one data directory (16-data-model-and-storage.md §2)`
- TO: `### Requirement: NFR-INST-003 Library and backups in one data directory (16-data-model-and-storage.md §2)`
