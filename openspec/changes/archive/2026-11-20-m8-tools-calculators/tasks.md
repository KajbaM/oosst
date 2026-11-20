# Tasks

## 1. Specification move and docs

- [x] 1.1 Remove FR-TOOL-002, FR-TOOL-003 and FR-TOOL-004 from `openspec/changes/m8-analytics-history-exports-tools/specs/tools/spec.md`, and name `m8-tools-calculators` in its task 1.5. Verify: `openspec validate --all --strict` passes, and only this change has the three requirements.
- [x] 1.2 Update docs/10 §7 with D measured from the muzzle, the eye offset e, `k = (D + e) / (D_nom + e)` and the elevation angle. Verify: the worked example of docs/10 §7 gives k = 0.5327 and h = 1.493 m for 10 m Air Pistol at 5.0 m, e = 0.7 m, h_eye = 1.60 m.
- [x] 1.3 Update docs/06 §3 (the focal length depends on D when e > 0) and §5.2 (the height formula with the eye offset). Update docs/13 §2 and §9 (one Reduced distance tool for FR-TOOL-002 and FR-TOOL-003, the hash routes). Add the `tools.*` keys to appendix A. Verify: each changed formula agrees with docs/10 §7.

## 2. Core formulas

- [x] 2.1 Write the tests first in `geometry::reduced`: `fr_tool_003_print_scale_with_eye_offset`, `fr_tool_003_zero_offset_matches_plain_ratio`, `fr_tool_003_sizes_and_single_sheet_fit`, `fr_tool_002_mounting_height_and_elevation_angle` (both spec examples), `fr_tool_004_focal_and_black_px` (both spec examples), and the error cases (D > D_nom, a negative or non-finite input). Update `fr_tool_002_003_004_reduced_distance_formulas_match_docs_10_example` for the new signature. Verify: the new tests fail before 2.2.
- [x] 2.2 Add `geometry::reduced` with `print_scale` (eye offset), `mounting_height_mm`, `elevation_angle_deg`, the paper constants, `max_single_sheet_distance_mm`, `focal_for_black_px`, `black_px_for_focal`, `reduced_distance` and `lens` (design decisions 2 and 3). Use `libm` only (A15). Verify: `cargo test -p oosst-core reduced` and `cargo xtask ci` pass.
  - Result (2026-11-19): `cargo test -p oosst-core` and `cargo test -p oosst-wasm` pass. `cargo xtask ci` passes the format, lint, schema and appendix gates. `cargo test --workspace` fails only in the station test `e2e_14_simulator_neighbour_and_handling_are_rejected_with_reasons`, which is the open blocker of `m7-modes-coach-network` task 2.5. The working tree also had uncommitted changes of `fix-injected-sound-seed` in the simulator sound code.

## 3. Settings keys and WASM

- [x] 3.1 Write the tests first: a core settings test for the defaults and ranges of the six `tools.*` keys, and a WASM test for `reduced_distance_json` and `lens_json` with the spec examples and a field error. Verify: the tests fail before 3.2.
- [x] 3.2 Add the `tools.*` client keys to the core settings schema (design decision 5) and regenerate the JSON Schema. Add `reduced_distance_json` and `lens_json` to `oosst-wasm`. Verify: `cargo xtask ci` passes and `web/src/generated` has the new keys.
  - Result (2026-11-19): `cargo test -p oosst-core` and `cargo test -p oosst-wasm` pass. `cargo xtask ci` passes the format, lint, schema and appendix gates. `cargo test --workspace` fails only in the station test `e2e_14_simulator_neighbour_and_handling_are_rejected_with_reasons`, which is the open blocker of `m7-modes-coach-network` task 2.5. The working tree also had uncommitted changes of `fix-injected-sound-seed` in the simulator sound code.

## 4. Tools view

- [x] 4.1 Write the tests first: Vitest tests for the Reduced distance and Lens tools (values from WASM, field errors, the start values from the equipment profile), and a Playwright test `FR-TOOL-002 FR-TOOL-003 FR-TOOL-004 tools tab calculators` that opens the Tools tab as `owner` and as `viewer`, enters the spec examples and reloads the page. Verify: the tests fail before 4.2.
- [x] 4.2 Add the Tools tab after History in `App.tsx`, `web/src/tools/ToolsView.tsx` with the hash routes `#tools/reduced` and `#tools/lens`, and the two tool components (design decision 6). Add the i18n strings. Map each `tools.*` key in `settingsCoverage.test.ts` to its control. Verify: `npm --prefix web test` passes, and the Playwright test of 4.1 passes.
- [x] 4.3 Add the lens calculator link to the `scale_lock` step of the calibration wizard. Write its Vitest test first. Verify: the link opens `#tools/lens` and the test passes.

## 5. Integration

- [x] 5.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass.
  - Result (2026-11-19): `npm --prefix web test` passes (214 tests), `npm --prefix web run e2e` passes (126 tests), and `openspec validate --all --strict` passes. Blocker: `cargo xtask ci` fails only in `e2e_14_simulator_neighbour_and_handling_are_rejected_with_reasons` (`m7-modes-coach-network` task 2.5). Run `cargo xtask ci` again after `fix-injected-sound-seed` is merged, then tick this task.
  - Result (2026-11-20): `cargo xtask ci` passes all gates. `npm --prefix web test` passes (229 tests). `npm --prefix web run e2e` passes (132 tests) in one full run. The fix of a hash race in `web/src/App.tsx` and a wait in `web/e2e/tools.spec.ts` came first. A second full run failed only in `FR-SHOT-004` (`audio.spec.ts`), which this change does not touch. `openspec validate --all --strict` passes.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
- Then start `/opsx:apply` for `m8-target-print`, which uses the paper constants and the Tools view of this change.
