# Proposal

## Why

FR-PRO-003 (readiness checklist) and FR-CAL-016 (calibration warnings) are M6 requirements without an implementation (`openspec/GAPS.md`, batch 7). docs/13 §3 asks for a live checklist of camera, microphone, calibration and disk space, with a link to each fix.

## What Changes

- Core rules in `oosst-core::readiness`: the calibration warnings (missing, old, target changed, scale not locked), the low disk space rule and an RFC 3339 time parser.
- Two settings: `calibration.max_age_days` (default 14) and `storage.min_free_mb` (default 1024). Appendix A lists them; the generic settings forms show them.
- Station route `GET /api/v1/readiness?target_id=…` (`read` class, `17`) with the items camera, microphone, calibration and disk.
- The Live view shows the checklist when no session runs, for the target of the last session. An item that is not ready shows the next step and an "Open settings" button.
- `docs/21` §8 records the defaults (A-RDY-1 to A-RDY-4): the place of the checklist (the product has no Home view) and the meaning of "the target changed".
- Concrete scenarios replace the placeholders of FR-PRO-003 and FR-CAL-016. `LIMIT` in `xtask/src/placeholders.rs` goes down by 2.

## Capabilities

### Modified Capabilities

- `profiles`: FR-PRO-003.
- `calibration`: FR-CAL-016.

## Impact

`crates/oosst-core/src/readiness.rs`, `crates/oosst-core/src/settings/`, `crates/oosst-station/src/readiness_api.rs`, `history/calibration.rs`, `access.rs`, `main.rs`, `web/src/ReadinessChecklist.tsx`, `web/src/readiness.ts`, `web/src/App.tsx`, the settings schema, appendix A, `docs/13` §3, `docs/17`, `docs/21` §8.
- Correction (2026-11-24, same day): `ui.footer.calibration_age_warn_days` (default 14) already held this limit for the footer, so `calibration.max_age_days` is removed (A3) and the readiness check uses the footer key. The scenarios and `docs/21` A-RDY-3 name the footer key.
