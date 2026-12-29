# Results of a whole day on the range hub

## Why

The ranking of the hub (FR-HUB-009) has only the present session of each lane. A competition with more shooters than lanes has two or more relays. When the second relay starts, the results of the first relay go away, and the range officer must join the results by hand.

## What Changes

- The view Results can show all sessions of one day: the copies in the library of the hub and the active sessions of the lanes.
- Each pair of discipline and session mode has its own ranking.
- Optionally, the ranking has only the best result of each shooter.
- New route `GET /api/v1/history/results?from=&to=` with the results of a time range.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `hub`: new requirement FR-HUB-011.

## Impact

`crates/oosst-station/src/history/results.rs` (new), `history_api.rs`, `web/src/hub/` (`dayModel.ts`, `ResultsView.tsx`), docs/13 §5.4, docs/17 §4.5, the user documentation. The library format does not change.
