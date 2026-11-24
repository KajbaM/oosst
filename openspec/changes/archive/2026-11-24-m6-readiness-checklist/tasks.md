# Tasks

## 1. Core and settings

- [x] 1.1 Add `oosst-core::readiness` with tests. Verify: `cargo test -p oosst-core readiness`.
- [x] 1.2 Add `calibration.max_age_days` and `storage.min_free_mb` to the schema and appendix A. Verify: `cargo xtask schema`, `cargo xtask ci`.

## 2. Station

- [x] 2.1 Add `GET /api/v1/readiness`. Verify: `cargo test -p oosst-station --test readiness`.

## 3. Web

- [x] 3.1 Show the checklist in the Live view when no session runs. Verify: `npm --prefix web test`, `npx playwright test e2e/readiness.spec.ts`.

## 4. Spec

- [x] 4.1 Write the MODIFIED blocks, the docs entries, and lower `LIMIT` by 2. Verify: `openspec validate --all --strict`.
