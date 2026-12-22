# Proposal: history-replay-start

## Why

In History, a replay that stands before the shot time hides the shot. A click on Replay shot for the same shot did nothing, so the shot stayed hidden. The project owner saw this on 2026-11-16 (`openspec/GAPS.md`). A second click on the same time of a timeline graph also did nothing.

## What Changes

- Each selection of a shot in History shows its complete trace and the shot again, also when the shot is already selected.
- Each click on a timeline graph moves the playhead, also to the same time as the click before.

## Capabilities

### Modified Capabilities

- `replay`: FR-REP-002.

## Impact

- `web/src/HistoryView.tsx`, `web/src/TargetView.tsx` and `web/src/coach/ShotDrawer.tsx`.
