# Tasks

## 1. Metrics

- [x] 1.1 Add the core image-quality metrics. Verify: `cargo test -p oosst-core quality`.
- [x] 1.2 Report them in the camera performance. Verify: `cargo test -p oosst-station --test image_quality`.

## 2. Wizard

- [x] 2.1 Show the checks in the wizard step; Accept passes the step. Verify: `cargo test -p oosst-core wizard`, `npx playwright test e2e/wizard.spec.ts --project calibration-wizard --grep FR-CAL-003`.

## 3. Spec

- [x] 3.1 Write the MODIFIED block and the docs notes, and lower `LIMIT` by 1. Verify: `openspec validate --all --strict`.
