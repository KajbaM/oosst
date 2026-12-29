# Time left of each lane on the hub

## Why

A tile of the hub shows the phase of its lane, but not the time that is left. The range officer must go to a lane to read the clock.

## What Changes

- Each lane tile shows the time left in the phase, the state of a time window and a pause.
- The values come from the timer view that the station sends 4 times per second. The hub gets no new message and no new formula.

## Capabilities

### New Capabilities

- `hub`: FR-HUB-013.

### Modified Capabilities

None.

## Impact

`web/src/hub/`, `web/src/TimerBar.tsx` (the countdown is now in `useCountdown.ts`), docs/13 §5.4, the user page of the range hub.
