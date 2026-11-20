# Tasks

## 1. Specification move and docs

- [x] 1.1 Remove FR-HIST-001…004 from the umbrella `specs/history/spec.md`. Verify: `openspec validate --all --strict` passes.
- [x] 1.2 Update docs/11 §6 (grouping, bests and volume rules), docs/13 §6 (the shooter filter and the Progress panel) and docs/17 (the progress route and the list fields). Verify: the docs agree with the specs.

## 2. Core progress

- [x] 2.1 Write the tests first: `fr_hist_002_group_by_week_and_month`, `fr_hist_003_personal_bests`, `fr_hist_004_training_volume`, and WASM tests for the three exports. Verify: the tests fail before 2.2.
- [x] 2.2 Add the `progress` module and the WASM exports (design decision 2). Verify: the tests of 2.1 pass.

## 3. Station

- [x] 3.1 Write the tests first: `fr_hist_002_progress_route_entries` (two sessions, metric means from `shot_metric`) and `fr_hist_001_session_list_has_shooter_and_fire_mode`. Verify: the tests fail before 3.2.
- [x] 3.2 Add the progress query, the route, its access row and the list fields (design decision 1). Verify: the tests of 3.1 pass.

## 4. Web

- [x] 4.1 Write the Vitest tests first: the shooter filter in `historyScope.test.ts` (old values decode), and `progressData.test.ts` (filtered entries to the core input). Verify: the tests fail before 4.2.
- [x] 4.2 Add the shooter filter, `ProgressPanel.tsx` and `progressData.ts` (design decisions 3 and 4), with i18n strings. Verify: the tests of 4.1 and the existing web tests pass.
- [x] 4.3 Write the Playwright test: `FR-HIST-001…004 History shooter filter, progress, bests and calendar`. Verify: it passes.

## 5. Integration

- [x] 5.1 Run `cargo xtask ci`, rebuild the WASM package, and run `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass, and record the change size.
  - Result (2026-11-20): `cargo xtask ci` passes. `npm --prefix web test` passes (253 tests). The first full e2e run failed in FR-DATA-001 (horizontal overflow at 390 px from the bests table; fixed with a scroll area) and in the zoom test of `ui.spec.ts`, which passed alone (`openspec/GAPS.md`). The second run passed 141 tests. `openspec validate --all --strict` passes. Size: about 900 changed lines.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
