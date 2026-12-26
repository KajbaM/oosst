## Why
A name can have 80 characters. A check with names of this length found views that are wider than the window:

- Live on a phone, with a long session name: 1094 px too wide.
- History, when another session has a long name: 33 px too wide on a computer, 493 px on a tablet and 617 px on a phone. The cause is the select "Compare with", which is as wide as its longest option.
- Settings, Library, with a long shooter or equipment name: the name is below the buttons of its row, and the page is 216 px (tablet) or 631 px (phone) too wide.

The same check with right-to-left names, emoji and HTML characters found no defect. The list of the sessions shows "1 shots".

## What Changes
- New requirement FR-UI-013: a long name does not make a view wider than the window.
- "1 shot" in the session list, in the series dots and in the calendar of the Progress tab.

## Impact
Capability: ui-general. Code: `web/src/controls.css`, `styles.css`, `ShooterProfiles.css` and `i18n.ts`.
