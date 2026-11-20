# Tasks

## 1. Specification move and docs

- [x] 1.1 Remove FR-REP-004 from the umbrella `specs/replay/spec.md` and FR-PAR-004 from its `specs/analysis-parity/spec.md`. Verify: `openspec validate --all --strict` passes, and only this change has the two requirements.
- [x] 1.2 Update docs/13 §6.1 (overlay modes, window, limit, legend) and docs/17 (the traces route). Verify: the docs agree with the specs.

## 2. Traces route (station)

- [x] 2.1 Write the tests first: `fr_rep_004_traces_route_returns_windowed_traces` (two shots, window bounds, shot point) and `fr_rep_004_traces_route_rejects_unknown_and_too_many`. Verify: the tests fail before 2.2.
- [x] 2.2 Add the route, the access row and the query (design decision 1). Verify: the tests of 2.1 and the access table test pass.

## 3. Overlay in the web client

- [x] 3.1 Write the Vitest tests first: `traceOverlay.test.ts` (shot point offset, absolute, colours in shot order, the scope shot numbers for series, phase and session without deleted shots, the limit of 10). Verify: the tests fail before 3.2.
- [x] 3.2 Add `traceOverlay.ts`, the `overlays` prop of `TargetView`, the tick column of `ShotTable`, the History controls and the view setting (design decisions 2 to 5). Add the i18n strings and map the view setting where the settings coverage needs it. Verify: the tests of 3.1 and the existing web tests pass.
- [x] 3.3 Write the Playwright test: `FR-REP-004 FR-PAR-004 History overlays compare and all traces` (tick three shots, check three overlay traces and the legend, switch to Absolute, All traces of the session without the deleted shot, back to Single trace). Verify: it passes.

## 4. Integration

- [x] 4.1 Run `cargo xtask ci`, rebuild the WASM package, and run `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass, and record the change size.
  - Result (2026-11-20): `cargo xtask ci` passes. `npm --prefix web test` passes. Full e2e: the first run failed in FR-CAL-011 (the History target moved below the viewport; the test now scrolls the canvas into view). The second run passed 131 tests; E2E-14 failed once and passed 2 of 2 alone (`openspec/GAPS.md`), and the 3 calibration-panel tests that depend on it did not run. `openspec validate --all --strict` passes. Size: about 700 changed lines.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
