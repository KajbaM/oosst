# Tasks

## 1. Core and station

- [x] 1.1 Write the tests first: two sessions on one day at 09:00 and 18:00 and one session on the day before, given newest first, give three points in start-time order (`crates/oosst-core/src/progress.rs`); `GET /api/v1/history/progress` has `started_utc` (`crates/oosst-station/src/history/tests.rs`). Then sort by the start time and the id, and add `started_utc`. Verify: `cargo xtask ci` passes.

## 2. UI

- [x] 2.1 Write the tests first: the scenarios "Sub-tabs", "Progress tab layout" and "Bests table is not clipped" (`web/e2e/historyProgress.spec.ts`). Write the test "Filters fit the sidebar" (`web/e2e/controlStyle.spec.ts`). Then add the sub-tabs, move the progress view to the Progress tab and keep the sidebar for the filters and the list, one filter per row. Verify: `cargo xtask web` and the History e2e tests pass.
- [x] 2.2 Write the tests first: the scenarios "Date axis", "Time order" and "Legend" (`web/src/progressData.test.ts`, `web/src/AnalysisCharts.test.tsx`). Then add the date axis and the legend value, and replace the colour literal with a token. Verify: `cargo xtask web` passes; screenshots at 1280×800 and 820×1180 show no clipped text.

## 3. Close

- [ ] 3.1 Update docs/design 11 §6, 13 §6 and 17, `docs/user/` and the History screenshots, and the CHANGELOG. Archive the change, then delete its archive folder.
