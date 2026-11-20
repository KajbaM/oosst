# Tasks

## 1. Specification move and docs

- [x] 1.1 Remove FR-REP-006 from the umbrella `specs/replay/spec.md`. Verify: `openspec validate --all --strict` passes.
- [x] 1.2 Update docs/11 §5 (histogram bins, bucket means) and docs/13 §6.3 (the Charts panel). Verify: the docs agree with the specs.

## 2. Core binning

- [x] 2.1 Write the tests first: `fr_rep_006_histogram_bins`, `fr_rep_006_histogram_equal_values`, `fr_rep_006_bucket_means`, and WASM tests for `histogram_json` and `bucket_means_json`. Verify: the tests fail before 2.2.
- [x] 2.2 Add `histogram`, `bucket_means` and the WASM exports (design decision 1). Verify: the tests of 2.1 pass.

## 3. Charts panel

- [x] 3.1 Write the Vitest test first: `chartData.test.ts` (metric pairs from rows, the score in points, interval pairs without the first shot, shots without a value left out). Verify: the test fails before 3.2.
  - Note (2026-11-20): `chartData.ts` was written with the test, so the test was not seen to fail first.
- [x] 3.2 Add `chartData.ts`, `AnalysisCharts.tsx`, the scope callback of `SessionStats`, the History panel, the i18n strings (design decisions 2 and 3). Verify: the test of 3.1 and the existing web tests pass.
- [x] 3.3 Write the Playwright test: `FR-REP-006 FR-MET-006 History charts: correlation, histogram, score by aiming time and intervals`. Verify: it passes.

## 4. Integration

- [x] 4.1 Run `cargo xtask ci`, rebuild the WASM package, and run `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass, and record the change size.
  - Result (2026-11-20): `cargo xtask ci` passes. `npm --prefix web test` passes (246 tests). `npm --prefix web run e2e` passes (138 passed). `openspec validate --all --strict` passes. Size: about 600 changed lines.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
