# Tasks

## 1. Tests and scenarios

- [x] 1.1 Add `crates/oosst-station/tests/startup.rs` (NFR-PERF-006). Verify: `cargo test -p oosst-station --test startup`.
- [x] 1.2 Add `web/src/bundleSize.test.ts` and `web/e2e/performance.spec.ts` (NFR-PERF-008). Verify: `npm --prefix web test`, `npm --prefix web run e2e`.
- [x] 1.3 Write the MODIFIED blocks and lower `LIMIT` by 2. Verify: `openspec validate --all --strict`, `cargo xtask placeholders`.
