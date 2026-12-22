# Proposal: dataset-run-isolation

## Why

`oosst-station replay` and `record-raw --simulate` opened the library and the settings of the user. Each run added a session with the title `replay` to the library of the user, and the stored settings of the user could change the decisions of a replay. The developer commands of `AGENTS.md` and `docs/dev/README.md` have this effect. Only `cargo xtask golden` and the tests set the `OOSST_*_PATH` overrides.

## What Changes

- `replay` and `record-raw --simulate` keep the library and the settings in a new temporary folder, and delete the folder at the end.
- `record-raw` with a real camera does not change: it needs the camera settings and the calibration of the user.
- The `OOSST_HISTORY_PATH`, `OOSST_SETTINGS_PATH` and `OOSST_APP_SETTINGS_PATH` overrides still win.

## Capabilities

### Modified Capabilities

- `data-storage`: FR-DATA-009.

## Impact

- `crates/oosst-station/src/locations.rs`, `main.rs`, `history/mod.rs` (`is_default_library`).
- docs/16 §2, docs/19 §3.2, `docs/dev/README.md`.
- A replay always uses the default settings. `cargo xtask golden` did this already, so the golden results do not change.
