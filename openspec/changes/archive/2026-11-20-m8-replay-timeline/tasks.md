# Tasks

## 1. Specification move and docs

- [x] 1.1 Remove FR-EXT-004 from the umbrella `specs/extensibility/spec.md`, FR-REP-003 from its `specs/replay/spec.md` and FR-MET-010 from its `specs/metrics/spec.md`. Delete an umbrella spec file that has no requirement left. Verify: `openspec validate --all --strict` passes, and only this change has the three requirements.
- [x] 1.2 Update docs/13 §6.2 (lanes, synchronised zoom, playhead, brush, the wheel rule), docs/11 §7 (MV20, MV21) and docs/17 (the `audio` field of the shot detail). Verify: the docs agree with the specs of this change.

## 2. Window metrics (core and WASM)

- [x] 2.1 Write the tests first: `fr_met_010_mv20_circle_window`, `fr_met_010_mv21_linear_window` and `fr_met_010_empty_window` in the core, and a WASM test for `window_metrics_json`. Verify: the new tests fail before 2.2.
- [x] 2.2 Add `metrics::window_metrics` and `window_metrics_json` (design decision 5). Verify: the tests of 2.1 pass.

## 3. Shot detail audio (station)

- [x] 3.1 Write the test first: `fr_rep_003_shot_detail_has_audio_envelope_and_events` (an envelope stream and two sound events in the window, 10 ms buckets, dBFS values) and the `audio` = `null` case. Verify: the test fails before 3.2.
- [x] 3.2 Add `audio` to the shot detail (design decision 7). Verify: the test of 3.1 passes.

## 4. Lanes in the web client

- [x] 4.1 Write the Vitest tests first: `laneData.test.ts` (lane data for distance with references and the shot marker, X/Y, speed, audio with event markers, gaps at breaks, no audio) and the shared range functions in the same file (zoom around a point, pan, clamp to the full window, reset), and the brush metrics through WASM. Vitest runs only `*.test.ts` files, so the component behaviour (synchronised lanes, playhead line, brush) is in the Playwright test of 4.3. Verify: the new tests fail before 4.2.
- [x] 4.2 Add `laneData.ts` and `TimelineLanes.tsx` (design decisions 1 to 3). Use them in `AnalysisGraphs.tsx` for the per-shot graphs. Add the i18n strings. Verify: the tests of 4.1 and the existing web tests pass.
- [x] 4.3 Write the Playwright test first: `FR-REP-003 FR-MET-010 History lanes zoom together, follow the playhead and show brush metrics` (zoom one lane and check the other ranges, play and check the playhead line moves, drag a window and check the four metrics and the target highlight attribute, clear). Verify: the test fails before 4.4.
  - Note (2026-11-20): the wiring of 4.4 was written before this test, so the test was not seen to fail first. It passes against the finished code.
- [x] 4.4 Add `onPlayheadChange` and `brush` to `TargetView`, and wire the lanes, the brush metrics panel and the highlight in `HistoryView` (design decisions 4 and 6). Verify: the Playwright test of 4.3 passes.

## 5. Integration

- [x] 5.1 Run `cargo xtask ci`, rebuild the WASM package, and run `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass, and record the change size.
  - Result (2026-11-20): `cargo xtask ci` passes (a first run failed once in the unrelated `mpi_zero` test, which passed 3 of 3 alone; `openspec/GAPS.md` lists it). `npm --prefix web test` passes (234 tests). `npm --prefix web run e2e` passes (133 passed, 1 skipped) after `live.spec.ts` FR-DATA-001 was updated for the lanes. `openspec validate --all --strict` passes. Size: about 1,300 changed code lines (+435/−2 in existing files, 865 in new files, of which about 330 are tests), above the target of about 800 lines.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
