# Tasks

## 1. Specification move and docs

- [x] 1.1 Remove FR-REP-005 from the umbrella `specs/replay/spec.md`. Verify: `openspec validate --all --strict` passes.
- [x] 1.2 Update docs/13 §6.1 (the Episodes panel and the episode replay) and docs/17 (the episode route). Verify: the docs agree with the specs.

## 2. Core loader and episode route

- [x] 2.1 Write the tests first: a core test `fr_rep_005_recorded_episode_has_no_shot`, a WASM test for `load_episode_json`, and station tests `fr_rep_005_episode_route_returns_points_and_metrics` and `fr_rep_005_episode_route_refuses_shot_and_unknown_episodes`. Verify: the tests fail before 2.2.
- [x] 2.2 Add `load_recorded_episode`, `load_episode_json`, the route, its access row and the query (design decisions 1 and 2). Verify: the tests of 2.1 pass.

## 3. History episodes

- [x] 3.1 Write the Vitest test first: `episodeRows.test.ts` for the row filter (non-shot and stored only) and the formatting of start time and duration. Verify: the test fails before 3.2.
- [x] 3.2 Add `recordedEpisode.ts`, `EpisodeList.tsx` and the History wiring (design decision 3), with i18n strings. Verify: the test of 3.1 and the existing web tests pass.
- [x] 3.3 Write the Playwright test: `FR-REP-005 FR-MET-008 History lists and replays non-shot episodes` (two episodes listed with metrics, replay episode 2 with no shot marker and a working Play, back to a shot). Verify: it passes.

## 4. Integration

- [x] 4.1 Run `cargo xtask ci`, rebuild the WASM package, and run `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass, and record the change size.
  - Result (2026-11-20): `cargo xtask ci` passes. `npm --prefix web test` passes. `npm --prefix web run e2e` passes (136 passed) after the episode table got a horizontal scroll area (FR-MET-005 mobile width check). `openspec validate --all --strict` passes. Size: about 650 changed lines. Note: the station route tests and the query were written in one step, so the route tests were not run before the query existed.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
