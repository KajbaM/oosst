## Why

A review of the browser client on 2026-12-25 found messages that the user saw one time only, and a cue of a former session.

1. The user hid a banner, for example "the microphone does not capture". The condition ended and came again later. The banner stayed hidden until a reload of the page.
2. The second station error or stream gap with the same text gave no toast.
3. A cue of a former session that was not due yet stayed in the client. It could play at the wrong time in the next session. A cue of the next session with the same session time counted as a copy and did not play.
4. The toast "Session discarded" of a simulator session showed 10 s until the end.

## What Changes

- A hidden banner comes again when its condition ended for 10 s or more and then comes back. A condition that comes and goes in a shorter time stays hidden.
- Each station error and each gap gives its own toast.
- Another session cancels the cues of the former session.
- The countdown of the discard toast uses the clock of the browser between two messages.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui-general`: FR-UI-004, two scenarios.
- `modes`: FR-MOD-004, one scenario.
- `sessions`: FR-SES-004, one scenario.

## Impact

- `web/src/` (`Notifications.tsx`, `App.tsx`, `cueScheduler.ts`, `cueOutput.ts`, `SessionRuntime.tsx`). No change of the station.
