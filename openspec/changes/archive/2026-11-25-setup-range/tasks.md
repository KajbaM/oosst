# Tasks

- [x] 1.1 Move the range rule into the core and use it in the station and the wizard. Verify: `cargo test -p oosst-core nfr_acc_003`, `cargo test -p oosst-station nfr_acc_003`.
- [x] 1.2 Show the range check in the wizard. Verify: `npx playwright test e2e/wizard.spec.ts --project calibration-wizard --grep NFR-ACC-003`.
- [x] 1.3 Write the MODIFIED block and lower `LIMIT` by 1. Verify: `openspec validate --all --strict`.
