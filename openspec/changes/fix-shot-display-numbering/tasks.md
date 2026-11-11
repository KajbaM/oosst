# Tasks

One pull request.

## 1. Tests first

- [x] 1.1 Add a core test `fr_ses_007_statistics_group_series_by_series_index`: shots with series_index 1, 1, 2 give two series, and shots without series_index use the series size. Verify: it fails on the current code.
- [x] 1.2 Add vitest `fr_ses_006_views_show_the_display_number`: the last-shot card label, the live panel label and the series selection use display_number and series_index for a shot list with a deleted shot. Verify: it fails on the current code.
- [x] 1.3 Add the Playwright test `FR-SES-006 undo renumbers the next shot in every view`: fire 3 shots with the simulator, undo, fire 1 more. Verify: the last-shot card, the live panel, the shot table and the History table show 3, not 4; it fails on the current code.

## 2. Core statistics (FR-SES-007)

- [x] 2.1 Add optional `series_index` to `SessionShot` and group series by it in `series_stats`, with the size fallback. Expose the core default series size through WASM. Verify: test 1.1 passes and `cargo xtask ci` is green.

## 3. Web views (FR-SES-006, FR-LIVE-003)

- [x] 3.1 Show the display label on the last-shot card and in "AT SHOT n". Select the current series by `series_index` for the strip and the series total. Remove `SERIES_SIZE` from `ShotSummary.tsx`. Verify: test 1.2 passes.
- [x] 3.2 Filter Composite series by `series_index`. Remove `SERIES_SIZE` from `CompositeView.tsx`. Verify: vitest for the filter.
- [x] 3.3 Show the display label in the History shot table and in the session statistics shot references (best, worst, series first and last), and keep the record number for links. Verify: vitest for the label lookup.
- [x] 3.4 Use the display label in the Replay, Delete and Restore button names. Give deleted rows unique names without a display number. Update E2E-04 to the new names. Verify: E2E-04 passes with every assertion kept.
- [x] 3.5 Give the core correction planner the series_index of each shot, so the series scope of a last-shot correction follows the session actor, and remove the station SERIES_SIZE constant (A3). Live and History corrections use it. Verify: core test where a delete in series 1 moves the series start, a station test for the Live and the History correction with scope series after a delete, and `cargo xtask ci`.

## 4. Verification

- [x] 4.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run lint`, `npm --prefix web run typecheck` and `npm --prefix web run e2e`. Verify: all pass, and test 1.3 passes.
- [x] 4.2 Run `openspec validate --all --strict`. Verify: it passes.
