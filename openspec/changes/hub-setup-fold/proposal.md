# More space for the lanes during a relay

## Why

The range bar of the hub has the preset and one name field for each selected lane. With 10 selected lanes, this part was 220 px high. It stayed on the screen during the relay, when no lane can get a new session. On a screen of 1600×1000 px, the hub then showed only 5 of the 10 lanes.

## What Changes

- The preset, the start list and the button New session are in one part, "Set up a new session".
- The part is open while the selected lanes can get a new session. It closes when a selected lane starts.
- The user can open and close the part.

## Capabilities

### Modified Capabilities

- `hub`: new requirement FR-HUB-020.

## Impact

`web/src/hub/RangeBar.tsx`, `web/src/hub/rangeModel.ts`, `web/src/hub/HubView.tsx`, `web/src/hub/HubView.css`, docs/13 §5.4, `docs/user/use/range-hub.md`. The range commands do not change.
