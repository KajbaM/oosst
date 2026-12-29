# Open the station of a lane from the hub

## Why

A tile shows a small part of a lane. To see the shots, the trace or the settings of a lane, the user must know the address of its station and type it.

## What Changes

- The name of an online station on its tile is a link to the UI of the station.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `hub`: new requirement FR-HUB-015.

## Impact

`web/src/hub/`, docs/13 §5.4, the user page of the range hub. The hub makes no new connection: the browser opens the link.
