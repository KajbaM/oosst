## Why

The station has no shooter table. Equipment profiles store only fingerprints. The New session dialog cannot choose a shooter, equipment, discipline or fire mode. Scoring therefore ignores the discipline projectile, and camera control values are keyed per device, not per equipment.

## What Changes

- Add the `shooter` table, REST endpoints and a profile page: create, edit, archive (FR-PRO-001).
- Make equipment profiles hold camera identity, mode, control values, detection settings, audio settings, fingerprints and the projectile override (FR-PRO-002).
- Key camera control values by equipment profile (FR-CAP-007).
- Add shooter, equipment, discipline, fire mode and the other overrides to the New session dialog and to `session.new` (FR-SES-001).
- Use the discipline projectile diameter, with the override order session, then equipment, then discipline (FR-SCO-006).
- Store `fire_mode` in the session and use it for the gates (FR-SHOT-004).

Out of scope:
- Profile selection of calibration profiles (`calibration-versions` uses the equipment profile chosen here).
- The readiness checklist (FR-PRO-003, Should).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `profiles`: FR-PRO-001, FR-PRO-002.
- `capture`: FR-CAP-007.
- `sessions`: FR-SES-001.
- `scoring`: FR-SCO-006.
- `shot-detection`: FR-SHOT-004.

## Impact

- `crates/oosst-station/src/history` (schema migration for `shooter`, session columns), `session_actor` (`NewSessionSpec`), `camera.rs` (control value store), `app_settings.rs`.
- `crates/oosst-core`: `effective_projectile_mm` caller, discipline data from `oosst-spec/data/disciplines.json`.
- `web/src`: New session dialog, profile pages.
- Database: schema version increases by one.
