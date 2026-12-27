## Why
The tests of the laptop layout use the size of the screen, 1366×768. The bars of the browser and of the desktop take a part of it, so the page has about 640 px. A laptop with a 1920×1080 screen and 150 % scaling has about 600 px.

- Below 620 px, the page scrolled and the target had 563 px. The lower half of the target was not in view during a session.
- At 640 px, the replay and zoom controls below the target were cut, and the user could not reach them.
- On a phone in landscape, the target was higher than the screen.
- On a phone in portrait (390×844), the session controls of the owner used four rows. The target started at 650 px, so most of it was not in view (2026-12-27).

## What Changes
- The Live view fits the viewport from a height of 480 px (FR-UI-007). On a low screen, each bar of the target uses one row, and the target is smaller.
- The target panel scrolls when its parts need more height, so no control is out of reach.
- On a phone in landscape, the target is not higher than the screen.
- On a phone, the session bar shows the main controls in one row. The button "More controls" shows the others. The trace legend is below the target, and the top bar has no button for the keyboard shortcuts.

## Impact
Capability: ui-general (FR-UI-007). This change contains the scenario of `no-pull-reload` for the same requirement, so archive `no-pull-reload` first. Code: `web/src/styles.css`. The layout at 1366×768 and above does not change.
