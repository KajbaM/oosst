# Tasks

## 1. Detection

- [x] 1.1 Add the core flicker detector. Verify: `cargo test -p oosst-core flicker`.
- [x] 1.2 Feed it in the camera vision worker and report it in the camera performance and the readiness check. Verify: `cargo test -p oosst-station --test flicker`.

## 2. UI and settings

- [x] 2.1 Show the warning on the camera page and in the readiness checklist; add `ui.footer.flicker_warn_pct`. Verify: `npm --prefix web test`, `npx playwright test e2e/live.spec.ts --grep FR-PAR-011`.

## 3. Spec

- [x] 3.1 Write the MODIFIED block and the docs notes, and lower `LIMIT` by 1. Verify: `openspec validate --all --strict`.
