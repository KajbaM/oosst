# Proposal

## Why

FR-CAL-003 asks for an image-quality assistant: sharpness, contrast, blur estimate and fps check (docs/10 §6.2). The wizard step showed only a notice (`openspec/GAPS.md`, batch 7).

## What Changes

- `oosst-core::vision::quality`: the 10–90 % edge width along 32 radial profiles, the contrast (median background − median black) / 255, and the blur at 50 mm/s, with the pass flags of docs/10 §6.2.
- The camera vision worker measures the held circle every 25 frames and reports `image_quality` in the camera performance.
- The wizard image-quality step shows the four checks (sharpness, contrast, blur, frame rate) with advice. The step only advises: Accept passes it without a parameter change (core wizard change).
- `docs/10` §6.2 records the method and the sampling floor of the edge width (a perfect edge reads about 1.3 px). The user guide describes the step.
- Concrete scenarios replace the placeholder of FR-CAL-003. `LIMIT` in `xtask/src/placeholders.rs` goes down by 1.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-003.

## Impact

Core (`vision/quality.rs`, `wizard/mod.rs`, `wizard/tests.rs`), station (`camera.rs`, `camera/platform.rs`), web (`CalibrationWizard.tsx`, `types.ts`, `i18n.ts`, `e2e/wizard.spec.ts`), docs/10, `docs/user/setup/calibration.md`.
- The station test `fr_cal_007_wizard_start_without_a_session_creates_a_quick_zero_session` expected 409 for accept on the image-quality step. It now expects the step to pass and checks the 409 on the scale-lock step without a result.
