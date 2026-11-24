# Proposal

## Why

NFR-PERF-006 (start to ready) and NFR-PERF-008 (WASM size and UI load) have the migration placeholder scenario, and no test checks them (`spec-scenarios-batch-6`).

## What Changes

- A station test measures the time from the start of the binary to "ready": the UI answers, the microphone runs, and the camera of the first camera session is connected (`crates/oosst-station/tests/startup.rs`).
- A Vitest test checks the gzip size of `web/pkg/oosst_wasm_bg.wasm` (`web/src/bundleSize.test.ts`).
- A Playwright test checks the UI load time from the local station (`web/e2e/performance.spec.ts`).
- Concrete scenarios replace the placeholders of NFR-PERF-006 and NFR-PERF-008. `LIMIT` in `xtask/src/placeholders.rs` goes down by 2.
- The tests use simulated devices on the CI machine. A real camera with slow firmware and the reference laptop are not tested.

## Capabilities

### Modified Capabilities

- `nfr-performance`: NFR-PERF-006, NFR-PERF-008.

## Impact

Tests and `openspec/specs/nfr-performance/spec.md`. No product code change.
