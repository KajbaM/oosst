## Context

The core has `geometry::AimTransform` (orientation, optional k1, reference pixel, scale, roll, zero) and `geometry::calibration::recompute_in_scope`. The station calls only `oosst_core::camera_to_aim` (`camera.rs:607`, `camera.rs:782`). Zero changes are applied by translating stored shots and samples (`zero.rs`). `aim.v1` records store raw `u_px`, `v_px` and `r_px`. The `equipment_profile` table exists and is used for fingerprints only.

## Goals / Non-Goals

**Goals:**
- One transform path for live, shot and recompute.
- Any stored aim value can be derived again from raw data and a calibration version (rule A9).

**Non-Goals:**
- Wizard UI and new measurement procedures.
- Lens-distortion setup UI (FR-CAL-008 is M8).

## Decisions

1. **Calibration parameters are one core type.** One serialisable value holds orientation, scale, roll, zero, A/V offset, lens and reference pixel. `calibration_version.params_json` stores it. Reason: one definition (rule A2, A3).
2. **Versions are append-only rows with a parent.** A change writes a new row and moves `calibration_profile.current_version_id`. Rows are never updated. Alternative: store a diff. Rejected because full rows make recompute simple and deterministic.
3. **The session stream records version changes.** The station writes a `calibration_event` row with the session id, the time on the session clock and the version id. Recompute builds a timeline from these rows. Alternative: a version id in every `aim.v1` record. Rejected because it changes the record format (rule A12) and wastes space.
4. **Zero-only changes keep the translation path.** A zero change moves every aim point by exactly the delta (docs/10 §6.7). Scale, roll and orientation changes recompute from raw pixels. Both paths write versions and audit entries.
5. **Sessions recorded before this change get version zero.** The migration creates one profile and one version per existing equipment and target pair, with the stored settings. Their samples resolve to that version.

## Risks / Trade-offs

- [Recompute of a long session is slow] → Run it as the existing recompute job, off the real-time path, with progress.
- [Old sessions have no raw-pixel record] → Version-1 `aim_sample` traces are read-only (docs/16 §4.7a). Allow only translation for them and say so in the UI.
- [Two changes need the equipment profile] → Use the default equipment profile now. `profiles-and-session-setup` adds the selector.

## Migration Plan

1. Add a numbered migration that creates the three tables and the version-zero rows.
2. Test it on the previous-version fixture.
3. Back up the library before migration, as the existing framework does.
Rollback: restore the pre-migration backup.
