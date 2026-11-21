# Proposal

## Why

docs/13 §7.4 and docs/16 §8 ask for a Settings → Data page: the library location, automatic daily backups (7 kept), "Backup now", "Restore from backup", export and import, and delete data (FR-SET-009). The station has the library, the session file and the settings file, but no backups and no Data page.

## What Changes

- Backups: the writer thread writes a consistent copy with `VACUUM INTO` to `backups/oosst-<UTC>.db` next to the library. The station makes one automatic backup per calendar day (at start and then every hour it checks), and keeps the newest 7 automatic backups. "Backup now" makes a manual backup; manual backups are not pruned.
- Restore: the writer thread copies a backup into the live library with the SQLite online backup API, after a safety backup of the current library. Then it runs the migrations (an older backup) and reloads the custom targets. The station refuses a restore while a session is created, running or paused.
- Delete data: "Delete all sessions" removes every stored session after a typed confirmation (`DELETE`) and a safety backup. Shooters, equipment, calibration, presets, targets and settings stay.
- REST (docs/17 §4.10, owner for writes): `GET /api/v1/data` (location, size, session count, backups), `POST /api/v1/data/backup`, `POST /api/v1/data/restore` `{name}`, `POST /api/v1/data/delete-sessions` `{confirm: "DELETE"}`.
- Settings → Data band with the location, the backup list (Restore per row with a confirmation), Backup now, Delete all sessions, the Settings file section (FR-SET-011) and a pointer to the History session files (FR-DATA-005).
- Move FR-SET-009 from the umbrella with concrete scenarios.

Requirement ids: FR-SET-009.

Out of scope:
- Moving the library to another folder from the UI. The page shows the location; `OOSST_HISTORY_PATH` sets it.
- Backup encryption and remote copies (NFR-SEC-002: no outbound network).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings`: FR-SET-009 (ADDED).

## Impact

- `crates/oosst-station`: rusqlite feature `backup`; a backups module in `history/`; writer ops; a data API module; access rows; a periodic task; tests.
- `web/src/`: `DataSettings.tsx`, i18n, Playwright test.
- `oosst-spec/docs/16` §8, `docs/17`, `docs/13` §7.4.
