# Proposal

## Why

docs/07 §3 says custom targets (national or club targets) use the target format and are fully supported, and FR-SCO-008 asks for a custom target editor with validation, preview, import and export. The station knows only the five built-in targets: `target_data(id)` returns a bundled file, and `GET /api/v1/targets` is a fixed list. The editor needs storage and an API first. This change is the station part; `m8-target-editor` adds the editor and moves FR-SCO-008.

## What Changes

- Library table `target_definition` (docs/16 §4: id, name, json, version, created_utc, updated_utc) with a schema migration (A12). Only custom targets are rows; built-ins stay bundled.
- A target registry in the station: `target_data(id)` gives a built-in file or a stored custom target. Sessions, the calibration wizard, the simulator and the history recompute use it without other change.
- REST (docs/17 §4.3): `GET /api/v1/targets` lists the built-ins and the custom targets with `source`; `GET /api/v1/targets/{id}`; `POST /api/v1/targets` (a new custom target, id `custom_<uuid>`); `PATCH /api/v1/targets/{id}` (JSON merge patch of a custom target, `version` + 1); `DELETE /api/v1/targets/{id}`; `GET /api/v1/targets/{id}/export`; `POST /api/v1/targets/import`. Each write passes `Target::load` of the core (A2). Built-ins are read-only (409).
- A custom target that the running or paused session uses cannot be deleted or changed (409). A saved session keeps its own copy of the target (`session.target_json`), so a later change or delete does not change history.
- WASM `validate_target_json` for the editor.

Requirement ids: FR-SCO-008 (station part), FR-SCO-001 (custom targets load).

Out of scope: the editor UI (`m8-target-editor`).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None in this change (FR-SCO-008 moves in `m8-target-editor`).

## Impact

- `crates/oosst-station/src/`: history schema migration and `target_definition` rows, a target registry module, a targets API module, access rows, the 11 `target_data` call sites (return type), tests.
- `crates/oosst-wasm` (`validate_target_json`).
- `oosst-spec/docs/16` §4, `docs/17` §4.3.
