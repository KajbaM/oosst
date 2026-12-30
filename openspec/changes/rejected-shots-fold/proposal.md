# Short list of rejected shots

## Why

The Live view shows the last five rejected shots above the shot table, for the complete session. A 25 m rapid fire match starts with a phase for dry shots only. Each dry shot there gives the line "Phase closed". These five lines then stay during the match. On a laptop, they take the place of the shot table.

## What Changes

- The list shows the newest rejected shot. The older ones are behind the text "Older (n)", which opens the list. Each of them keeps its button Promote or Restore.
- The list has all rejected shots of the session, not only five.

## Capabilities

### Modified Capabilities

- `live-view`: FR-LIVE-011.

## Impact

`web/src/SessionRuntime.tsx`, `web/src/styles.css`. No change of the station.
