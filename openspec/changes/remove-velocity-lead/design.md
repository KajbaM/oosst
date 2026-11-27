# Design

## Context

`ShotSettings` has `#[serde(default, deny_unknown_fields)]`. When the field goes, a stored document with `shot.velocity_lead_ms` fails to parse. `AppSettingsStore::load_from` then uses the defaults for every setting and shows a `load_error`. That would reset all settings of a user who saved the key once (for example through the settings export, FR-SET-011, which writes every key).

Settings enter the station at three points in `crates/oosst-station/src/app_settings.rs`:
- `parse` of the settings file (`settings.v1.json`).
- `set_equipment_layer` (the equipment-scoped values of the current equipment profile; the key has scope `equip`).
- The settings import (FR-SET-011).

## Goals / Non-Goals

**Goals:**
- Stored documents with the old key load with all their other values.
- The removal of a key is visible (A10).

**Non-Goals:**
- No settings file version change. The file stays `settings.v1`, because the remaining keys keep their meaning.

## Decisions

1. **One list of retired keys in the core.** `oosst_core::settings` gets `RETIRED_KEYS: &[&str] = &["shot.velocity_lead_ms"]` and a pure function `strip_retired(&mut Value) -> Vec<(String, Value)>`. It removes each retired key from a settings JSON document and returns the removed keys with their values. Defaults and rules stay in the core (A2, A3). Alternative: `#[serde(skip_deserializing)]` on a kept field. Rejected: the schema would still list the key, and the UI would still offer it.

2. **The station applies it at every entry point.** `parse`, `set_equipment_layer` and the import call `strip_retired` before the schema validation and the deserialization. For each removed key the station logs one `info` entry with the key and the old value. The next save writes the document without the key.

3. **Remove FR-PAR-013 from the open M8 change.** The requirement is only in the ADDED delta of `m8-analytics-history-exports-tools`. Its archive would add a requirement that the product will never have. The change deletes that block and the FR-PAR-013 rows of the M8 audit notes stay as history.

## Risks / Trade-offs

- [A user set a non-zero lead and expects an effect] → The key never had an effect. The log entry names the key and the value. `docs/11` §3.3 points to `shot.delay_us`.
- [Another open change edits the same M8 delta] → Edit only the FR-PAR-013 block. Commit explicit paths.

## Migration Plan

1. The first load after the update removes the key and logs it.
2. The next save writes the document without the key.
3. Rollback: an older build reads a document without the key with the default 0. No data is lost.
