# Proposal

## Why

75 requirements still have the migration placeholder scenario ("the result satisfies the requirement text above"), so they cannot be checked (spec-consolidation phase 2, NFR-MAIN-005). This batch replaces the placeholders of the `calibration` capability with concrete requirement text and scenarios that the existing tests and code show. The scenarios use the values that the tests check.

## What Changes

- Concrete requirement text and scenarios for FR-CAL-001, FR-CAL-002, FR-CAL-004, FR-CAL-005, FR-CAL-006, FR-CAL-007, FR-CAL-010, FR-CAL-011, FR-CAL-012, FR-CAL-014 and FR-CAL-015. The placeholder scenario keeps its name (an OpenSpec MODIFIED block cannot drop a scenario) with concrete WHEN and THEN lines. The other scenarios of these requirements stay as they are.
- Each new scenario names its test file. The tests are in `crates/oosst-core/src/geometry/mod.rs`, `geometry/params.rs`, `geometry/properties.rs`, `wizard/tests.rs`, `wizard/tests_tap.rs`, `correction.rs`, `session/tests_engine.rs`, `session_stats.rs`, `crates/oosst-station/src/ws_calibration_tests.rs`, `calibration_api.rs`, `history/calibration.rs`, `history/correction.rs`, `history/recalibration.rs`, `session_actor/tests.rs`, `session_actor/tests_storage.rs`, `crates/oosst-station/tests/calibration_wizard.rs`, `calibration_import.rs`, `web/src/previewOrientation.test.ts`, `web/e2e/ui.spec.ts`, `live.spec.ts`, `recalibrate.spec.ts` and `wizard.spec.ts`.
- These requirements keep their placeholder, because no test checks them:
  - FR-CAL-003: the image-quality step is a placeholder. The wizard shows "The image-quality checks (focus, exposure, contrast) are not available yet." (`crates/oosst-core/src/wizard/mod.rs`, `web/e2e/wizard.spec.ts`). No code measures the sharpness, the contrast, the blur or the fps.
  - FR-CAL-016: no code and no test gives the warnings for a calibration older than 14 days, a changed target or a scale that is not locked.
- `LIMIT` in `xtask/src/placeholders.rs` goes from 72 to 61 (the count was 72 at the archive).

No behaviour change.

## Findings

These findings do not change a test or a tolerance. They need a human decision or a later change.

- FR-CAL-006: the passing tap-test test (`crates/oosst-core/src/wizard/tests_tap.rs`) checks the offset within 1 ms with 6 taps. AT-SHOT-06 (`09` §11) needs 12.0 ± 0.5 ms with 8 taps. The ignored test with 8 taps gives 12.63 ms. `openspec/GAPS.md` records this gap.
- FR-CAL-010: the station test (`crates/oosst-station/tests/calibration_wizard.rs`) accepts the shot positions and the AT-CAL-06 change within 0.1 mm. The core test checks the exact values. `10` §10 gives no tolerance.
- FR-CAL-004: no test checks the scale mode `manual`. The code uses `s_locked` for `manual` as for `locked` (`crates/oosst-core/src/geometry/params.rs`).
- FR-CAL-007: `13` §7.5 lists a device and mode check step, an optional "Learn my shot" step and an end summary with a version diff. The wizard has the 6 steps of `10` §6 only, and no test checks the other parts.
- FR-CAL-015: the existing scenario "Every calibration change creates a version" names lens and reference pixel changes. The tests show versions for the reasons `wizard`, `nudge`, `manual` (zero entry, orientation, roll, scale, recalibration), `last_shot`, `mpi` and `import`. No test changes the lens or the reference pixel. The existing scenario "Profile per equipment and range setup" is shown only in part: a test creates the empty profile of an unknown pair, and the session stores the profile of its equipment and target. No test changes the equipment of a running station.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `calibration`: the requirements above (MODIFIED).

## Impact

- `openspec/specs/` (after the archive) and `xtask/src/placeholders.rs`. No code change.
