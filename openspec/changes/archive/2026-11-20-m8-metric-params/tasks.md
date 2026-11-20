# Tasks

## 1. Specification move and docs

- [x] 1.1 Remove FR-MET-002 and FR-MET-006 from `openspec/changes/m8-analytics-history-exports-tools/specs/metrics/spec.md`. Verify: `openspec validate --all --strict` passes, and only this change has the two requirements.
- [x] 1.2 Update docs/11: §2.1 (the inside test of each aiming zone), §2.2 (kind groups and the centre of a shot that is not valid), §2.3 (the DA modes read the group MPI), §5 (the correlation `null` rules and the minimum n) and §7 (MV16 to MV19). Add the live trace item to `openspec/GAPS.md`. Verify: the docs agree with the specs of this change.

## 2. Correlation (core and WASM)

- [x] 2.1 Write the tests first: `fr_met_006_mv8_reference_vector`, `fr_met_006_too_few_pairs`, `fr_met_006_no_variance`, `fr_met_006_skips_incomplete_pairs` and `fr_met_006_perfect_correlation_p_zero` in the core, and a WASM test that `correlation_json` returns the MV8 values. Verify: the new tests fail before 2.2.
- [x] 2.2 Add `metrics::correlation` and `correlation_json` (design decision 8). Verify: the tests of 2.1 pass.

## 3. Modes and centres (core)

- [x] 3.1 Write the tests first: `fr_met_002_mv16_aiming_zone_options`, `fr_met_002_mv17_ten_a_center_options` (with the sighter group and the causal first shot), `fr_met_002_aap_center_mode`, `fr_met_002_mv18_da_options` and `fr_met_002_mv19_s2_window`, and a test that `MetricParams::from_settings` copies each `metrics.*` value. Verify: the new tests fail before 3.2.
- [x] 3.2 Add the modes to `MetricParams`, `ShotCenters`, `shot_centers`, the `aap` centre and the mode rules in `core.timing` and `core.position` (design decisions 1 to 6). Verify: the tests of 3.1 and the existing metric tests pass.

## 4. Station wiring

- [x] 4.1 Write the tests first: a session actor test `fr_met_002_live_session_uses_session_metric_settings` (S2 window 500 ms and `aap_to_shot`), and history tests `fr_met_002_history_uses_stored_metric_settings` (History detail and recompute with `control_time_ms` = 2000) and `fr_met_002_missing_settings_json_uses_defaults`. Verify: the new tests fail before 4.2.
- [x] 4.2 Use `MetricParams::from_settings` and `shot_centers` in the session actor, and the stored-settings helper in History, the recompute job and the episode metrics (design decision 7). Change the reason of the `metrics.*` exemptions in `web/src/settingsCoverage.test.ts`. Verify: the tests of 4.1 pass.

## 5. Integration

- [x] 5.1 Run `cargo xtask ci`, rebuild the WASM package, and run `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass, and `git diff --stat` shows the change size.
  - Result (2026-11-20): `cargo xtask ci` passes all gates. The WASM package was rebuilt. `npm --prefix web test` passes (229 tests). `npm --prefix web run e2e` passes (132 passed, 1 skipped). `openspec validate --all --strict` passes. Size: about 900 changed code lines (+536/−75 in existing files, 292 in new files), a little above the target of about 800 lines.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
- Tick the umbrella task 1.1 when this change is archived, if every other item of 1.1 is done.
