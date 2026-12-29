# Shooter on the lane tile

## Why

The range officer sees the shooter of a lane only in the table below the tiles. With many lanes, the table is outside the screen.

## What Changes

- Each lane tile shows the name of the shooter above the target.

## Capabilities

### New Capabilities

- `hub`: FR-HUB-014.

### Modified Capabilities

None.

## Impact

`web/src/hub/HubView.tsx`, docs/13 §5.4, the user page of the range hub.
