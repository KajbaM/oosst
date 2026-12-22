# Proposal: import-recompute

## Why

FR-SCO-009 says that the station recomputes each ended session that another core version derived. The station did this only at its start. After the import of a session file of an older station, History showed the scores and the metrics of the older core until the next start. The restore of an older backup had the same defect.

`openspec/GAPS.md` also says that no test imports a session file of an older version (NFR-DATA-002). There is a test for version 12 only, and it does not use the import job of the station.

## What Changes

- The import job recomputes the imported session before it answers, when another core version derived the session. This is also true for "Replace" and "Copy".
- After the restore of a backup, the station recomputes the sessions of another core version, as it does at its start.
- A test imports a session file of each older schema version.

## Capabilities

### Modified Capabilities

- `scoring`: FR-SCO-009.
- `nfr-data-compat`: NFR-DATA-002.

## Impact

- `crates/oosst-station/src/history/` (`mod.rs`, `recompute.rs`, `tests_import.rs`), docs/16 §6.
- The API does not change. The import of an older session file takes longer, because it includes the recompute.
