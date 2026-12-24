# Proposal: topbar-fits-laptop

## Why

In each view other than Live, the top bar shows the status of a running session. With this status, the bar at 1366×768 needed three rows (117 px in place of 46 px), and at 1440 px it needed two rows. The page below moved down when a session started. A browser test failed once in CI for this reason.

## What Changes

- From 761 px to 1599 px width, a good connection shows only its green icon. The text is the title of the icon. A lost connection keeps its text.
- From 1360 px width, the top bar always has one row. A long lane name ends with an ellipsis, and its title has the full name.
- At 900 px width and less, the top bar does not show the input badge.
- The items of the top bar stay beside the product name, so a tablet needs two rows in place of three.
- The test of Previous and Next shot measures the position of the replay in the window.

## Capabilities

### Modified Capabilities

- `ui-general`: FR-UI-007.

## Impact

- `web/src/App.tsx`, `web/src/styles.css`.
- Tests: `web/e2e/responsive.spec.ts`, `web/e2e/history.spec.ts`.
- Docs: `docs/design/13` §11.
