# Proposal

## Why

NFR-ACC-003 asks that the system works over the 60–250 px black-disk diameter and warns outside it. The station had an untested warning with the range as a literal in station code, the wizard scale lock had no range check, and no test checked the detection at the range ends (`openspec/GAPS.md`, batch 6).

## What Changes

- `oosst-core::vision::quality::SETUP_RANGE_PX` and `in_setup_range` hold the rule (A2). The station scale-lock warning and the wizard scale-lock result use it.
- The wizard scale-lock result has `diameter_px` and `in_range`; the step shows the range check and advice.
- Tests: the cascade at r = 30 px and r = 125 px (RMS ≤ 0.03 px), the wizard result, the station warning text, and the wizard e2e range check.
- A concrete scenario replaces the placeholder. `LIMIT` in `xtask/src/placeholders.rs` goes down by 1.

## Capabilities

### Modified Capabilities

- `nfr-accuracy`: NFR-ACC-003.

## Impact

Core (`vision/quality.rs`, `vision/accuracy_tests.rs`, `wizard/scale.rs`), station (`camera/platform.rs`), web (`CalibrationWizard.tsx`, `i18n.ts`, `e2e/wizard.spec.ts`).
