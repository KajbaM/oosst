# Proposal

## Why

`station.log_level` and `storage.backups_keep` were gap keys: the station ignored them (A10), and the prune used its own constant 7 instead of the schema default (A3).

## What Changes

- The station installs a reloadable log level filter; `station.log_level` applies at start and after each settings change (`crates/oosst-station/src/logging.rs`). The diagnostics show the active level.
- The automatic backup prune keeps `storage.backups_keep` backups; the constant `KEEP_AUTOMATIC` is removed.
- The Station form shows the log level and the Storage form the backup count; the settings coverage test drops both gap exemptions.
- FR-SET-010 and FR-DATA-006 get a scenario each.

## Capabilities

### Modified Capabilities

- `settings`: FR-SET-010. `data-storage`: FR-DATA-006.

## Impact

Station `logging.rs`, `main.rs`, `equipment_api.rs`, `diagnostics.rs`, `data_api.rs`, `history/backups.rs`, `history/mod.rs`; web `settingFields.ts`, `i18n.ts`, `settingsCoverage.test.ts`.
