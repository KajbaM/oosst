# The preview controls show only when they work

## Why

The station changes the preview mode only before the start and while a session runs. When a session with preview mode on was paused or ended, the button "Preview on" stayed, and each click gave an error message. The PREVIEW sign also stayed after the end of the session. A test with random clicks found this.

## What Changes

- The button and the key V work only when the station accepts the change.
- The PREVIEW sign goes away at the end of the session. It stays during a pause.

## Capabilities

### Modified Capabilities

- `analysis-parity`: FR-PAR-008.

## Impact

`web/src/SessionControls.tsx`, `web/src/App.tsx`.
