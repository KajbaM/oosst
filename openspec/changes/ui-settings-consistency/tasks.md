# Tasks

## 1. Settings fields

- [x] 1.1 Write the test first: `settingsField.test.tsx` (the scenario "One field style"). Then make one field component, one hint format and translated enum values, and use it on all settings pages. Verify: `cargo xtask web` passes.
- [x] 1.2 Apply at once: remove the Apply buttons of the groups and the sections; a valid value applies when the field loses the focus. Update the e2e tests that click Apply. Verify: the full e2e suite passes.

## 2. Pages

- [x] 2.1 Remove the zero and the scale lock from the Camera page. Fix the sizes and the button styles of the review. Verify: screenshots before and after at 1280×800 and 820×1180, and the clipped-text check.
- [x] 2.2 Diagnostics: fix the value column of the Station card, and show the version only in About.
- [x] 2.3 Write the test first: a device node with an ACL entry for the user gives no group hint. Then change the permission check.
- [x] 2.4 Write the test first: a control with `data-setting-key` has no literal `min` or `max` (NFR-MAIN-003). Then take the ranges of the refractory time, the A/V offset, the trace length and the threshold from the settings schema.

## 3. Close

- [ ] 3.1 Update `docs/user/` and the user-guide screenshots, and the CHANGELOG. Archive the change, then delete its archive folder.
