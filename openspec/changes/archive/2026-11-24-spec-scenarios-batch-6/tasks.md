# Tasks

## 1. Scenarios

- [x] 1.1 Write the MODIFIED blocks from the code, the tests and CI (`crates/oosst-core/src/audio/dsp.rs`, `onset.rs`, `clock.rs`, `features.rs`, `fft.rs`, `gates.rs`, `context.rs`, `corpus_tests.rs`, `mod.rs`, `crates/oosst-core/src/geometry/mod.rs`, `interpolate.rs`, `properties.rs`, `crates/oosst-core/src/vision/accuracy_tests.rs`, `crates/oosst-core/src/lib.rs`, `oosst-spec/data/scoring-test-vectors.json`, `crates/oosst-core/src/session/tests_presets.rs`, `crates/oosst-core/benches/budgets.rs`, `crates/oosst-station/src/shot_decision.rs`, `audio_tests.rs`, `camera/platform.rs`, `session_actor/tests_runtime.rs`, `session_actor/tests_storage.rs`, `crates/oosst-station/tests/simulator_pipeline.rs`, `sound_events.rs`, `soak.rs`, `xtask/src/bench.rs`, `.github/workflows/nightly.yml`, `web/src/cueScheduler.test.ts`, `web/e2e/audio.spec.ts`, `calibration.spec.ts`, `modes.spec.ts`, `ui.spec.ts`). Verify: `openspec validate --all --strict`.
- [x] 1.2 Lower `LIMIT` to 75. Verify: `cargo xtask placeholders` lists 75.

## Workflow follow-up

- Archive this change with `/opsx:archive`.
