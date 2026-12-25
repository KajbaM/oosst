## Why

A walk through the first use on 2026-12-25 with a window of 1366 × 768 px showed that the shot table is not on the screen in two cases:

- **Demo:** the notice says "Click a row of the shot table to replay the shot". But the notice used the full width above the target and the table, so it pushed the table off the screen.
- **Each running session of the owner:** after the first shot, the session buttons need two rows. Then the first row of the shot table was only half visible. The test of the laptop layout did not see this, because its session has one row of buttons.

## What Changes

- The demo notice is above the target only. The table stays beside it.
- On a screen of 820 px height or less, each of the two Live graphs is 94 px high and not 112 px. The first shot row is then fully visible, also with two rows of buttons.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui-general`: FR-UI-010, the shot table during the demo.

## Impact

- `web/`: `App.tsx`, `StartGuide.tsx`, `StartGuide.css`, `LiveGraphs.tsx`, `styles.css`. No change of the station.
