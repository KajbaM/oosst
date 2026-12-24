# Proposal: view-error-boundary

## Why

An error while the page draws one view removed the whole page. The user then had an empty window, also during a session, and had to load the page again. Tests of the change `topbar-fits-laptop` showed this: a session without shots data in History made the page empty.

## What Changes

- An error of one view, of the target, of the Live graphs or of the side panel stops only this part. The top bar, the other views and the session controls continue.
- The part shows the error text and the button "Try again".
- An error outside these parts shows a message for the page with the button "Load the page again".

## Capabilities

### Modified Capabilities

- `nfr-reliability`: NFR-REL-007 (new).

## Impact

- New: `web/src/ViewBoundary.tsx`.
- `web/src/App.tsx`, `web/src/main.tsx`, `web/src/i18n.ts`, `web/src/styles.css`.
- Docs: `docs/design/13` §11.
