# Hub page for many lanes

## Why

A range can have 20 lanes. On a screen of 1920×1080 px, the hub page showed 12 tiles. The range officer did not see a lane with a problem below the edge of the screen.

A measurement on 2026-12-30 with 20 simulated lanes showed no problem of the speed: 13 % of the main thread of the page, 6 % of one core for the hub, and no long task.

## What Changes

- With more than 12 lanes, the tiles are smaller, so 20 lanes fit the screen.
- A line above the range bar lists the lanes that lost their connection, their camera or their microphone. A click shows the tile.

## Capabilities

### Modified Capabilities

- `hub`: new requirement FR-HUB-025.

## Impact

`web/src/hub/hubModel.ts`, `HubView.tsx`, `HubView.css` and `LaneTile.tsx`; docs/13 §5.4, `docs/user/use/range-hub.md`. The API does not change. The change uses the device state of `hub-lane-devices`.
