# Tasks

## 1. Specification move and docs

- [x] 1.1 Remove FR-MET-005 and FR-MET-007 from the umbrella `specs/metrics/spec.md` and FR-PAR-007 from its `specs/analysis-parity/spec.md`. Verify: `openspec validate --all --strict` passes.
- [x] 1.2 Update docs/11 §4 (series and phase aggregates, the metric trend) and docs/13 §6.3 (the info panel scope). Verify: the docs agree with the specs.

## 2. Core aggregates and trend

- [x] 2.1 Write the tests first: `fr_met_005_series_metric_aggregates_and_ring_counts`, `fr_met_005_phase_aggregates`, `fr_met_007_metric_trend` and `fr_met_007_metric_trend_skips_missing`, and a WASM test for `metric_trend_json`. Verify: the tests fail before 2.2.
- [x] 2.2 Add the series and phase fields, `metric_trend` and `metric_trend_json` (design decisions 1 and 2). Verify: the tests of 2.1 and the existing statistics tests pass.

## 3. Info panel and charts in the web

- [x] 3.1 Write the Vitest tests first: `statsScope.test.ts` (session, series, phase, ticked; the option lists; deleted shots left out). Verify: the tests fail before 3.2.
- [x] 3.2 Add `statsScope.ts`, the scope select, the §4 fields, the series and phase metric columns and ring counts, and the metric trend select (design decisions 3 to 5), with i18n strings. Verify: the tests of 3.1 and the existing web tests pass.
- [x] 3.3 Write the Playwright test: `FR-PAR-007 FR-MET-005 FR-MET-007 session info panel scopes and metric trend`. Verify: it passes.

## 4. Integration

- [x] 4.1 Run `cargo xtask ci`, rebuild the WASM package, and run `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass, and record the change size.
  - Result (2026-11-20): `cargo xtask ci` passes. `npm --prefix web test` passes (243 tests). `npm --prefix web run e2e` passes (137 passed). `openspec validate --all --strict` passes. Size: about 750 changed lines.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
