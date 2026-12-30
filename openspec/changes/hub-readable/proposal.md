# Readable tiles and results on the range hub

## Why

- A tile shows the complete target card. The ten of an air pistol target is then 6 % of the width of the tile, so a coach cannot see where the shots are.
- The view Results and the wall display show a table for each lane without a session: only dashes, with the title "simulator" or "No discipline". The people on the range do not understand it, and it takes the space of the results.
- On a phone, the table of the results is wider than the screen, and the total is the last column. The user sees the names, but not the results.

## What Changes

- The tile shows the black area of the target. A last shot outside of it makes the shown area larger, up to the card.
- The ranking of the present sessions leaves out the lanes without a session. When no lane has a session, the view tells this.
- The column of the total stays on the screen when the table scrolls to the side.

## Capabilities

### Modified Capabilities

- `hub`: new requirement FR-HUB-027.

## Impact

`web/src/hub/LaneTile.tsx`, `hubModel.ts`, `boardModel.ts`, `ResultsView.tsx`. No change of the station and of the stored data.
