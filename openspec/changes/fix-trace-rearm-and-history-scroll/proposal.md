# Proposal

## Why

Two defects found in owner testing on 2026-11-16 make the trainer unreliable:

1. After a shot, the live trace sometimes does not start again. The next shot is rejected with `not_aiming`. A promoted shot then has no trace of its own: it shows the trace of the shot before it. The owner's session `01a1d07f` has 6 promoted shots. Shot 10 in that session came 30 s after shot 9, and no trace started in that time.
2. In History, Previous shot and Next shot scroll the whole page down to the shot list. The user must scroll back up to see the replay.

## What Changes

- The held trace re-arms when the camera loses the target for `trace.outside_hold_ms`, as docs/08 §7 already says. Today, only aim that the camera still sees outside the target canvas re-arms it. The cause: the station sends the target loss to the trace only when the aiming state leaves TRACKING, and the held trace has already made the state leave TRACKING.
- While the trace is held, the station keeps the aim samples in a held run and stores them in the `aim.v1` stream. Today it drops them.
- A promoted shot gets the aiming run that contains its time: its trace start, its stored episode and its metrics. It no longer takes the trace start of an earlier shot.
- The History shot list gets its own vertical scroll area. Previous shot and Next shot scroll only that area to show the selected row. The page does not scroll.
- **Changed test:** the E2E test `FR-REP-002 Previous and Next shot follow the valid shots in History` asserts that the selected row is in the browser viewport. That assertion causes the page scroll. The test will assert that the page scroll position does not change and that the row is visible in the list scroll area. This replaces a requirement; it does not weaken one.

Requirement ids: FR-TRK-002 (re-arm on target loss, held runs, the episode of a promoted shot), FR-REP-002 (navigation scrolls the list only). Related, not changed: FR-SHOT-011 (promote; it is still ADDED by the open change `m7-coach-view`), FR-LIVE-002 (the display of the live trace does not change).

Out of scope:
- The History replay that starts at the first sample with the selected shot not visible ("bug 3"). The owner investigates it further. `openspec/GAPS.md` records it.
- The live display of a held run. The completed trace stays latched on the screen, as docs/08 §7 says.
- A camera stall (no frames at all). It still uses the current `tracking_lost` path. docs/08 §7 says that a stream gap alone does not prove a canvas exit.
- Repair of the promoted shots that are already stored. Their held samples were never recorded.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `tracking`: FR-TRK-002 gets scenarios for re-arm on target loss, held runs and the episode of a promoted shot.
- `replay`: FR-REP-002 navigation scrolls only the shot list. The delta starts from the FR-REP-002 text of the open change `history-shot-navigation`. Archive that change first.

## Impact

- `crates/oosst-core/src/trace.rs`: `LiveTrace` held state and held run.
- `crates/oosst-station/src/session_actor/simulator.rs`: absence reports while held, recording of held samples.
- `crates/oosst-station/src/session_actor/shots.rs` and `episodes.rs`: run lookup and episode for `shot.promote`.
- `web/src/HistoryView.tsx`, `web/src/styles.css`: list-only scroll.
- Tests: core unit tests, session actor tests, `web/e2e/history.spec.ts`.
- Docs: `oosst-spec/docs/08` §7, `09` §5.3, `13` §6.1, `16` §5.3, ADR-014 in `15`.
- Storage: no schema change. The `aim.v1` stream gets more samples: the held runs.
