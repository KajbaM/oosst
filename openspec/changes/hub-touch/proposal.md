# Range hub on a touch screen

## Why

A range officer walks behind the lanes with a tablet. On a touch screen, the check box of a lane was 13 px wide. The name of the lane, which opens another page, was near it and 22 px high. The rule of the station UI for touch screens (44 px, FR-UI-007) did not apply to the hub, because the hub page has another root element. The pairing page and the window of the camera preview did not have the rule too. On a phone, the results table made the page 4 px too wide.

## What Changes

- The rule for touch screens applies to all pages: the hub, the pairing page and the window of the camera preview too.
- The check box of a lane has a label as its hit target, 44 px or more in each direction.
- On a phone, the results table scrolls and not the page.

## Capabilities

### Modified Capabilities

- `hub`: new requirement FR-HUB-019.

## Impact

`web/src/styles.css`, `web/src/hub/HubView.css`, `web/src/hub/LaneTile.tsx`, `web/e2e/layoutChecks.ts` (moved from `responsive.spec.ts`), `web/e2e/hub.spec.ts`, docs/13 §5.4. The page of a computer with a mouse does not change.
