# Wall display of the results

## Why

The view Results is made for a screen that all people on the range see. But the controls stay on the screen, and nobody at the wall scrolls: a row below the edge of the screen never shows.

## What Changes

- "Wall display" in the view Results shows only the title, the time of day and the ranking in full screen.
- A long list turns its pages every 10 s.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `hub`: new requirement FR-HUB-016.

## Impact

`web/src/hub/`, docs/13 §5.4, the user page of the range hub.
