## Why

The rule `react-hooks/set-state-in-effect` has one exception: `web/src/TargetView.tsx` resets five states in effects. The target then draws one time with the old state, for example a new episode with the replay position of the former episode. Two flags protected the replay from late animation frames.

A second defect is in the replay of History. When the user presses Next shot two times before the first trace is loaded, the replay stops.

## What Changes

- The replay and the pan of the target use `useStateOf`. The two flags are not necessary, because a late frame of the former episode changes nothing.
- The auto zoom changes in the same picture as the trace.
- A click on a graph calls the replay through a ref. It is no longer a state of History and of the shot drawer.
- The replay mode stays while the next shot loads.
- The rule has no exception.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `analysis-parity`: FR-PAR-001 has one more scenario.
- `replay`: FR-REP-002 has one more scenario.

## Impact

- `web/src` and `web/eslint.config.js`. No change of the API.
