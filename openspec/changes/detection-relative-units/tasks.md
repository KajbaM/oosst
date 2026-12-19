# Tasks

## 1. Core

- [x] 1.1 Write the tests first: the jump gate, the D1 radius bounds and the D2 inlier tolerance at 1280 px are pct · 12.8 px (for example 6.4 px for the jump gate), and half of them at 640 px. Then add the `_pct` settings, convert them with the frame width, and remove the `_px` settings. Verify: `cargo xtask ci` passes, and the golden datasets do not change.
  - Done: `pct_of_width` and the `jump_px(width)`, `r_min_px(width)`, `r_max_px(width)` and `inlier_tol_px(width)` methods in `settings/detection.rs`. The tracker, D1, D2 and D3 use the width of each frame. D3 takes its bounds in %. Appendix A rows and the settings schema are updated.
- [x] 1.2 Write the tests first: the migration of stored files, of an equipment layer, of an import and of the stored settings of a session, with the former default, with another value and a saved mode, and with no saved mode. Each converted key is logged once. Then add the migration.
  - Done: core `settings::migrate_units` with `UnitContext`. The station calls it through `app_settings::migrate_units_logged` for the app settings file (width of the saved mode in the camera settings file), an equipment layer (mode of the profile, else the saved mode), an import (saved mode; a profile uses its own mode) and the stored settings of a session (width of the session frames, `keep_defaults`).
  - Owner decision 2026-12-19: the app settings file keeps the schema id `oosst.settings.v2`. The migration finds the former `_px` keys by their names. The migration satisfies A12, so the schema id does not change.
  - Owner decision 2026-12-19 (accepted): a converted value outside the range of the new key is clamped to the nearest limit, and the log shows the clamped value. Appendix A describes the clamp.

## 2. UI and documents

- [x] 2.1 Show the unit "% of image width" and the px value of the active camera mode next to each of the four fields. Regenerate the settings schema. Verify: `cargo xtask web` and the e2e tests of the detection settings pass.
  - Done: the schema marks the four keys with `x-oosst-unit: "pct_width"`. `SettingsField` shows the unit next to the input and "6.4 px in the active camera mode (1280 px wide)" under it. `CameraSettings` gives the width of the active camera mode through `FrameWidthContext` (`web/src/frameWidth.ts`); without an available camera, only the unit shows. The px value comes from the WASM export `pct_of_width` (A2). The labels have no unit. Tests: `web/src/frameWidth.test.tsx`, the e2e test in `web/e2e/devices.spec.ts` (160 px mode) and a unit check in `web/e2e/live.spec.ts`.
- [x] 2.2 Update docs/design 08 §4 to §6, appendix A, `docs/user/` and the CHANGELOG.
  - Done: docs/design 08 §4 to §6 and §11 give the `_pct` keys with the px values at 1280 px and 640 px. Appendix A has a note on the unit and the conversion. docs/design 13 §7.3 and docs/design 21 (Q-TRK-1, A-DET-3) use the new keys. The user guide page "Settings" describes the unit and the px line. No screenshot shows these fields, so no screenshot changed. One CHANGELOG line for the UI.

## 3. Close

- [ ] 3.1 Archive the change, then delete its archive folder.
