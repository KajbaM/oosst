# Ranking on the range hub

## Why

The results board of the hub shows the lanes in lane order. In a match, the shooters and the visitors want to see the places. Today someone must sort the totals by hand and apply the rule for equal totals. The board is also too small for a screen on the wall.

## What Changes

- The hub gets the view "Results": the ranking of the lanes in large text, one table for each discipline.
- Equal totals follow the ISSF rule 6.15.1. The core has the rule.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `hub`: new requirement FR-HUB-009.

## Impact

`crates/oosst-core/src/session/ranking.rs` (new), `crates/oosst-wasm/src/lib.rs`, `web/src/hub/`, docs/12 §7a, docs/13 §5.4 and the user documentation. The results board of the view "Lanes" does not change. The ranking has only the present session of each lane.
