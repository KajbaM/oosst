# A finger selects a time window on the History lanes

## Why

A drag on a lane selects a time window. The chart library uses mouse events, and a browser sends none for a drag with a finger. So a coach with a tablet could not select a window. Each mouse button moved the replay from a lane, also the right one that opens the menu of the browser.

## What Changes

- A horizontal drag with a finger selects the window. A vertical drag scrolls the page.
- A tap moves the replay, also directly after a drag.
- Only the main mouse button moves the replay.

## Capabilities

### Modified Capabilities

- `metrics`: FR-MET-010.
- `replay`: FR-REP-003.

## Impact

`web/src/TimelineLanes.tsx`, `web/src/styles.css`.
