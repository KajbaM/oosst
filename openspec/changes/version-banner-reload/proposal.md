## Why
A page that stays open during an update of OOSST runs the old version. The version banner told the user to reload the page, but it had no control for it. A tablet in full screen has no reload control of its own. The text used the word "core", which a user does not know.

## What Changes
- The version banner has the button "Load the page again" (FR-UI-004).
- The text of the banner says that OOSST has another version now.

## Impact
Capability: ui-general (FR-UI-004). Code: `web/src/App.tsx` and `web/src/i18n.ts`. No new setting and no change of stored data.
