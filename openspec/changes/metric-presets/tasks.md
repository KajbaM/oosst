# Tasks

## 1. Core

- [x] 1.1 Write the tests first: the scenario "Preset sets come from the core" of FR-MET-011 (`crates/oosst-core/src/metrics/registry_tests.rs`, a WASM test of `metric_presets_json`). Then add the preset sets to the registry and `metric_presets_json` to `oosst-wasm`. The project owner reviews the three sets. Verify: `cargo xtask ci` passes.

## 2. UI

- [x] 2.1 Write the tests first: the scenarios "Reset to default", "Apply a preset" and "Custom selection" (`web/src/AnalysisOptions.test.tsx`, an e2e test in `web/e2e/history.spec.ts`). Then add the preset select and "Reset to default". Verify: `cargo xtask web` and the History and Live e2e tests pass.

## 3. Close

- [ ] 3.1 Update docs/design 11 §2.6 and 13, `docs/user/` and the CHANGELOG. Archive the change, then delete its archive folder.
