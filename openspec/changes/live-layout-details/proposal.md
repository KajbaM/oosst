# Proposal: live-layout-details

## Why

A check of each view at six screen sizes found these defects of the Live view:

- The time labels of both graphs lost their lower half and the last label lost its right side, at each screen size.
- On a tablet, the units of the metric tiles went into the next tile, and the series totals went out of the panel.
- On a phone, the page of the owner was 424 px wide on a 390 px screen, and the loop panel of the replay went out of the screen.

## What Changes

- The graphs give the time labels their full height and width.
- The metric tiles use fewer columns when a tile is too narrow for its value and unit. Below 1280 px width, the values have a smaller text.
- Below 1280 px width, the series strip goes below the last shot.
- The session data wrap on a phone, each view tab shows its full name with six tabs, and the loop panel stays on the screen.

## Capabilities

### Modified Capabilities

- `ui-general`: FR-UI-007.

## Impact

- `web/src/LiveGraphs.tsx`, `web/src/styles.css`, `web/src/ShotSummary.css`, `web/src/ReplayTransport.css`.
- The Coach view uses the same graphs.
- Docs: `docs/design/13` §11.
