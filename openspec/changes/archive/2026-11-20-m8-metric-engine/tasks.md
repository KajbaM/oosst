# Tasks

## 1. Specification move and docs

- [x] 1.1 Remove FR-MET-003 and FR-MET-008 from `openspec/changes/m8-analytics-history-exports-tools/specs/metrics/spec.md`. Name `m8-metric-engine` and `m8-metric-params` in the umbrella task 1.1. Verify: `openspec validate --all --strict` passes, and only this change has the two requirements.
- [x] 1.2 Update docs/11: §2.6 (the `core.hold` and `core.release` keys), §3.1 (ellipse angle convention, sway frequency method), §3.2 (smoothed release velocity, `null` without a reversal, shift tie rule, `shift_best_tenths`), §3.4 (last C ms, whole duration, the C that applies) and §7 (MV10 to MV15). Update docs/17 for the `metrics` field of the episodes endpoint. Verify: the docs agree with the specs of this change.

## 2. Hold metrics (core)

- [x] 2.1 Write the tests first in `crates/oosst-core/src/metrics/tests.rs`: `fr_met_003_mv10_hold_ellipse_and_frequency`, `fr_met_003_mv10_short_control_zero_crossing`, `fr_met_003_mv11_settling`, `fr_met_003_mv13_hold_ratio_outside`, `fr_met_003_mv1_stationary_hold` and `fr_met_003_settling_null_without_samples`. Verify: the new tests fail before 2.2.
- [x] 2.2 Add the hold metrics to `core.hold` and their registry definitions (design decisions 1 to 4). Verify: the tests of 2.1 and the existing metric tests pass.

## 3. Release metrics (core)

- [x] 3.0 Add a `shot_metrics` benchmark (a 2 s trace at 100 Hz) to `crates/oosst-core/benches/` before the analyzer work. Verify: `cargo bench -p oosst-core` reports a baseline time per call.
  - Result (2026-11-20): `benches/metrics.rs` (`shot_metrics_2s_100hz`). Baseline at `6630cd7` in a temporary worktree: 36.7 µs per call. With the hold metrics and the full 0.1 Hz spectrum: 121 µs. With the two-step spectrum search (design decision 4): 63.8 µs.
- [x] 3.1 Write the tests first: `fr_met_003_mv12_release_constant_speed` (with `shift_best_ms`, `shift_best_tenths` and `release_quality`), `fr_met_003_mv14_time_since_reversal`, `fr_met_003_release_quality_stationary`, `fr_met_003_release_quality_uses_weights` (changed weights from the settings change the value) and a registry test that each new key has the analyzer `core.hold` or `core.release` and is not default visible. Verify: the new tests fail before 3.2.
- [x] 3.2 Add `core.release` to `ANALYZERS`, the release-quality weights to `MetricParams`, and the registry definitions (design decisions 5 to 7). Verify: the tests of 3.1 pass, and `cargo bench -p oosst-core` shows the `shot_metrics` time per call before and after (design risk 1).
  - Result (2026-11-20): all FR-MET-003 tests pass. `shot_metrics_2s_100hz`: 36.7 µs before, 75.3 µs after (2.07 times). That passes the limit of design risk 1, so `live_metrics` sets the new `MetricParams.extended` flag to false: `shot_metrics_basic_2s_100hz` = 35.4 µs.

## 4. Episode metrics (core and station)

- [x] 4.1 Write the tests first: a core test `fr_met_008_mv15_episode_last_and_whole`, and a station test `fr_met_008_episodes_api_returns_hold_metrics` that saves a session with a stored non-shot episode and a shot episode and reads `GET /api/v1/sessions/{id}/episodes`. Verify: the new tests fail before 4.2.
- [x] 4.2 Add `metrics::episode_metrics` and the `metrics` field of the episode rows (design decision 8). Verify: the tests of 4.1 pass.

## 5. Integration

- [x] 5.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Check that the History shot table offers the new metrics in its metric picker. Verify: all pass, and the change is at or below about 800 changed lines (`git diff --stat`).
  - Result (2026-11-20): `cargo xtask ci` passes all gates. `npm --prefix web test` passes (229 tests) on the rebuilt WASM. The first full `npm --prefix web run e2e` run failed only in `FR-CAP-005 opens dynamic camera settings` (`live.spec.ts:537`, "Scale not locked"), which this change does not touch; the test passed alone, and a second full run passed (132 passed, 1 skipped). `openspec validate --all --strict` passes. The WASM `metric_definitions_json`, which feeds the History metric picker, returns 39 definitions with the new keys.
  - Size: about 1,210 changed code lines (+615/−61 in existing files, 537 in new files; about 280 test lines and 135 registry lines). This is above the target of about 800 lines. The user accepted the size on 2026-11-20.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
- Start `m8-metric-params` (FR-MET-002, FR-MET-006) after this change is archived.
- Tick the umbrella task 1.1 only when every linked change of 1.1 is archived.
