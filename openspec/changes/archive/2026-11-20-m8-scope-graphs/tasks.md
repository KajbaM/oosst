# Tasks

## 1. Specification move and docs

- [x] 1.1 Remove FR-PAR-005 from the umbrella `specs/analysis-parity/spec.md`. Verify: `openspec validate --all --strict` passes.
- [x] 1.2 Update docs/11 §5 (the scope curve grid and interpolation, the probability generator) and docs/13 §6.3 (the scope graphs panel). Verify: the docs agree with the specs.

## 2. Core curves and probability

- [x] 2.1 Write the tests first: `fr_par_005_mean_distance_curve`, `fr_par_005_curve_counts_shots_with_samples`, `fr_par_005_mean_shift`, `fr_par_005_probability_without_dispersion` and `fr_par_005_probability_is_deterministic`, and WASM tests for `scope_curves_json` and `probability_json`. Verify: the tests fail before 2.2.
- [x] 2.2 Add `scope_curves`, `mean_shift`, `probability`, the Gaussian helper and the WASM exports (design decisions 1 to 3). Verify: the tests of 2.1 pass.

## 3. scope graphs panel

- [x] 3.1 Write the Vitest test first: `scopeGraphData.test.ts` for the data module (traces to the WASM input, the intervals bars, the coordination window). Verify: the test fails before 3.2.
- [x] 3.2 Add `ScopeGraphs.tsx`, the data module and the History wiring (design decision 4), with i18n strings. Verify: the test of 3.1 and the existing web tests pass.
- [x] 3.3 Write the Playwright test: `FR-PAR-005 scope graphs show scope-averaged curves`. Verify: it passes.

## 4. Integration

- [x] 4.1 Run `cargo xtask ci`, rebuild the WASM package, and run `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass, and record the change size.
  - Result (2026-11-20): `cargo xtask ci` passes. `npm --prefix web test` passes (249 tests). The first full e2e run failed in three History tests whose mocks have no traces route; the panel now treats a missing `traces` field as no traces. The second run passed 139 tests. `openspec validate --all --strict` passes. Size: about 750 changed lines.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
