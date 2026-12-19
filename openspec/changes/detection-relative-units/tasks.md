# Tasks

## 1. Core

- [x] 1.1 Write the tests first: the jump gate, the D1 radius bounds and the D2 inlier tolerance at 1280 px are pct · 12.8 px (for example 6.4 px for the jump gate), and half of them at 640 px. Then add the `_pct` settings, convert them with the frame width, and remove the `_px` settings. Verify: `cargo xtask ci` passes, and the golden datasets do not change.
  - Done: `pct_of_width` and the `jump_px(width)`, `r_min_px(width)`, `r_max_px(width)` and `inlier_tol_px(width)` methods in `settings/detection.rs`. The tracker, D1, D2 and D3 use the width of each frame. D3 takes its bounds in %. Appendix A rows and the settings schema are updated.
- [x] 1.2 Write the tests first: the migration of stored files, of an equipment layer, of an import and of the stored settings of a session, with the former default, with another value and a saved mode, and with no saved mode. Each converted key is logged once. Then add the migration.
  - Done: core `settings::migrate_units` with `UnitContext`. The station calls it through `app_settings::migrate_units_logged` for the app settings file (width of the saved mode in the camera settings file), an equipment layer (mode of the profile, else the saved mode), an import (saved mode; a profile uses its own mode) and the stored settings of a session (width of the session frames, `keep_defaults`).

## 2. UI and documents

- [ ] 2.1 Show the unit "% of image width" and the px value of the active camera mode next to each of the four fields. Regenerate the settings schema. Verify: `cargo xtask web` and the e2e tests of the detection settings pass.
- [ ] 2.2 Update docs/design 08 §4 to §6, appendix A, `docs/user/` and the CHANGELOG.

## 3. Close

- [ ] 3.1 Archive the change, then delete its archive folder.
