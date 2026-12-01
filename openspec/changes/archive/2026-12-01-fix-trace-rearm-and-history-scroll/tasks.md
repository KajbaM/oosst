# Tasks

Two pull requests: groups 1–4 (trace and promote, about 600 lines) and group 5 (History scroll, about 120 lines). Archive `history-shot-navigation` before this change, because both change FR-REP-002.

## 1. Re-arm on target loss (FR-TRK-002, D1)

- [x] 1.1 Add session actor tests `fr_trk_002_target_loss_rearms_held_trace` (shot, post-shot end, 1600 ms of camera frames without aim, return inside: a new episode starts and the next audio shot is accepted) and `fr_trk_002_short_loss_keeps_trace_held` (1000 ms: the shot is rejected with `not_aiming`). Verify: the first test fails on the current code and the second passes.
- [x] 1.2 Add `LiveTrace::is_held()` with a core unit test. Call `observe_absence` in `camera_rejected` when the state leaves TRACKING or the trace is held. Verify: tests 1.1 pass.

## 2. Held runs (FR-TRK-002, D2, D3)

- [x] 2.1 Add core tests `fr_trk_002_held_samples_form_runs` (inside samples while held go to a run; a gap longer than `trace.trace_gap_ms` starts a new run; a shorter gap sets `break_before`; the re-arm clears the runs; `translate_from` moves the held points) and `fr_trk_002_held_runs_are_bounded` (`MAX_POINTS`). Verify: they fail first.
- [x] 2.2 Add `HeldRun` to `LiveTrace` and pass `trace.trace_gap_ms` with the trace settings. Keep the live render unchanged. Verify: tests 2.1 pass, and the existing trace and WASM tests pass.
- [x] 2.3 Add a session actor test `fr_trk_002_held_samples_are_recorded` (held samples reach `recorded_points` with the run start as `episode_start_us`, in time order). Then record the newest held point in `record_trace_point`. Verify: the test passes, and a history test reads the held run back from `aim.v1`.

## 3. Promoted shot gets its run (FR-TRK-002, D4)

- [x] 3.1 Add session actor tests `fr_trk_002_promoted_shot_gets_held_run` (scenario "Promoted shot gets the held run": trace start 10.0 s, a stored shot episode, non-null metrics) and `fr_trk_002_promoted_shot_gets_earlier_episode` (gate rejection in episode A, promote after episode B starts: trace start of A). Verify: they fail on the current code.
- [x] 3.2 Add the run spans and the 120 s point ring to the session actor. Pass the trace start and the episode to `create_shot`. Make `promote` find the span by shot time, attach or store the episode, and compute metrics from the ring. Verify: tests 3.1 pass, and the existing promote tests pass.
- [x] 3.3 Add a history test: a promoted shot of a held run returns its run's samples from `GET /api/v1/history/sessions/{id}/shots/{n}`. Verify: the test passes.

## 4. Docs (FR-TRK-002)

- [x] 4.1 Update docs/08 §7 (target loss counts while held; held runs are recorded but not drawn), docs/09 §5.3 (a promoted shot gets the run that contains its time), docs/16 §5.3 (`aim.v1` has held runs) and add ADR-014 to docs/15. Verify: doc review, and no edit to docs/04, docs/05 or traceability.md.

## 5. History list scroll (FR-REP-002, D5)

- [x] 5.1 Change the E2E test `FR-REP-002 Previous and Next shot follow the valid shots in History`: replace `toBeInViewport` on the row with checks that `window.scrollY` does not change and that the row is fully inside the list scroll area. Add vitest `fr_rep_002_scroll_row_into_area` for the helper. Verify: both fail on the current code.
- [x] 5.2 Add `scrollRowIntoArea` and use it in `HistoryView.tsx` in place of `scrollIntoView`. Give `.history-shots .table-scroll` `max-height: min(60vh, 32rem)`. Verify: tests 5.1 pass, and the header row stays visible when the list scrolls.
- [x] 5.3 Update docs/13 §6.1: the shot list scrolls its own area; the page does not scroll. Verify: doc review.

## 6. Verification

- [x] 6.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run lint`, `npm --prefix web run build` and the full Playwright suite. Verify: all pass.
- [x] 6.2 Run `openspec validate --all --strict`. Verify: it passes.
- [x] 6.3 Manual, with the real camera: shoot, lower the gun until the camera loses the target for 2 s, aim again and shoot. The second shot is accepted with a trace. Then aim without a re-arm, shoot, promote the rejected event, and open the shot in History. The replay shows the trace before the shot. Verify: the owner confirms.
  - Result (2026-12-01): the owner confirmed the check with the real camera.

## Workflow follow-up

- `openspec/GAPS.md` has bug 3 (History replay starts at the first sample). This change does not close it.
- This change records held runs in `aim.v1`. The GAPS.md item A9, FR-DATA-003 (one record per processed frame, with reject flags) stays open.
