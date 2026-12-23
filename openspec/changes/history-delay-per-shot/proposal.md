# Proposal: history-delay-per-shot

## Why

The shot delay of a stored session can change after the fact. A shot without a trace sample at the new time keeps its time. But the station stored only one delay for each fire kind. The next delay change then moved the skipped shot by a delay that the shot never had. For example, a change to 15 ms and back to 0 moved a skipped shot 15 ms too early. History also did not show that shots were skipped (A10).

## What Changes

- Each shot has its own old delay, from its stored onset and A/V offset, or from the new field `delay_us` of the shot in an older session.
- History shows the number of moved shots and of skipped shots after a delay change.

## Capabilities

### Modified Capabilities

- `analysis-parity`: FR-PAR-014.

## Impact

- `oosst-station`: `history/delay.rs`, `session_actor/view.rs` (`ShotView.delay_us`, left out when it is not set).
- `web`: `HistoryView.tsx`.
- `docs/design/09` §6.1. No schema change.
