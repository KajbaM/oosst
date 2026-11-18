## Why

The station computes the aim point with the image-centre `camera_to_aim`. It ignores orientation, roll and the reference pixel. Calibration changes have no versions, so a retroactive correction cannot use the calibration timeline. The calibration wizard depends on this change.

## What Changes

- Use the complete core transform (`AimTransform`) in the station for live samples, shots and recompute (FR-CAL-001).
- Add calibration profiles and immutable calibration versions, per equipment profile and target (FR-CAL-015).
- Add the tables `calibration_profile`, `calibration_version` and `calibration_event` with a migration (FR-DATA-001).
- Record a version-change event in the session stream for each change.
- Make nudge, numeric zero and last-shot correction create versions (FR-CAL-011, FR-CAL-012).
- Recompute from raw detections over the calibration timeline, for zero, scale and roll changes (FR-CAL-014, FR-DATA-007).
- Allow last-shot correction of ended sessions from History (FR-CAL-011).

Out of scope:
- The wizard steps (`calibration-wizard`).
- The equipment profile selector in the New session dialog (`profiles-and-session-setup`). Until that change lands, the station uses the default equipment profile.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `calibration`: FR-CAL-001, FR-CAL-011, FR-CAL-012, FR-CAL-014, FR-CAL-015.
- `data-storage`: FR-DATA-001, FR-DATA-007.

## Impact

- `crates/oosst-station/src/camera.rs` (transform calls), `zero.rs`, `session_actor`, `history` (schema, migration, recompute), `sessions_api.rs`.
- `crates/oosst-core/src/geometry` and `correction.rs` (already have the math; may need a version timeline type).
- `web/src`: `ShotCorrection.tsx`, `HistoryView.tsx`.
- REST: new calibration profile and version endpoints. Update `oosst-spec/docs/17-api-and-protocol.md`.
- Database: schema version increases by one.
