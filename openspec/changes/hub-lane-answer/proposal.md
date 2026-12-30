# Lane that did not answer a range command

## Why

The tile of a lane showed "Refused:" for each lane that did not apply a range command. A lane without power, or with a slow network, did not refuse: the hub got no answer and does not know if the lane did the command. A range officer who reads "Refused" sends the command again or thinks that the session of the lane did not start.

## What Changes

- The tile shows "Refused:" only for an answer of the station.
- It shows "Not sent:" when the hub sent nothing to the lane, and "No answer:" when the lane gave no valid answer.

## Capabilities

### Modified Capabilities

- `hub`: new requirement FR-HUB-023.

## Impact

`web/src/hub/rangeModel.ts`, `LaneTile.tsx` and `HubView.tsx` of the same folder, docs/13 §5.4, `docs/user/use/range-hub.md`. The API does not change.
