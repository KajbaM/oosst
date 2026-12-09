## MODIFIED Requirements

### Requirement: FR-DATA-006 Automatic daily backups with a keep count
The station SHALL write an automatic backup of the library at the start and then once per day, SHALL keep the newest `storage.backups_keep` automatic backups (default 7) and every manual backup, and SHALL restore a backup on request when no session is open.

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

## RENAMED Requirements

- FROM: `### Requirement: FR-DATA-006 Automatic daily backups (7 kept)`
- TO: `### Requirement: FR-DATA-006 Automatic daily backups with a keep count`
