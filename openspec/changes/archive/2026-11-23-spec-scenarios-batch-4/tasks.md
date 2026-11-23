# Tasks

## 1. Scenarios

- [x] 1.1 Write the MODIFIED blocks from the code and the tests (`oosst-spec/data/scoring-test-vectors.json`, `crates/oosst-core/src/lib.rs`, `targets.rs`, `geometry/properties.rs`, `session/tests_engine.rs`, `session/tests_presets.rs`, `time_colors.rs`, `trace.rs`, `correction.rs`, `live.rs`, `vision/aiming.rs`, `crates/oosst-station/src/session_actor/tests_runtime.rs`, `session_actor/episodes.rs`, `history/schema.rs`, `tests/session_setup.rs`, `tests/crash_recovery.rs`, `tests/custom_targets.rs`, `web/src/targetRenderer.ts`, `SessionControls.tsx`, `LivePanel.tsx`, `NudgePad.tsx`, `ShotCorrection.tsx`, `scoreMode.ts`, `web/e2e/live.spec.ts` E2E-01, E2E-04, E2E-05, E2E-15, `ui.spec.ts` E2E-16, E2E-17). Verify: `openspec validate --all --strict`.
- [x] 1.2 Lower `LIMIT` to 109. Verify: `cargo xtask placeholders` lists 109.

## Workflow follow-up

- Archive this change with `/opsx:archive`.
