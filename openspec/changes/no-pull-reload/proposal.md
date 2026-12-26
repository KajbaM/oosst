## Why
On a tablet, a pull-down at the top of the page loads the page again. On a laptop, a swipe with two fingers on the touchpad opens the page before it. Both can happen by accident, for example when the user moves the target. After a load, the browser plays no signal cue until the user touches the page. Thus the shooter does not hear the start and stop signals of a timed session.

## What Changes
- The page of the app turns off both gestures (FR-UI-007). The user can still load the page again with the button of the browser.

## Impact
Capability: ui-general (FR-UI-007). Code: one rule in `web/src/styles.css`. The test checks the style, because a headless browser has no such gesture. A check on a real tablet is open.
