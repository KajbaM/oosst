# The target fills its panel in the Coach view

## Why

The panel of the live target has a fixed height of up to 760 px. On a phone and on a tablet the panel is narrow, so the width gives the size of the target. An empty band of 100 to 130 px is then above and below the target, and the user must scroll more to the other panels.

## What Changes

- The target area is a square of the panel width. It is lower only when the screen is low. The target does not get smaller.

## Capabilities

### Modified Capabilities

- `coach-view`: FR-COACH-001.

## Impact

`web/src/coach/CoachView.css`.
