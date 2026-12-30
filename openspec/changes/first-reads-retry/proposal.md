# The first reads of the page try again

## Why

The page reads the session, the targets, the modes, the settings and the target face one time at its start. When one of these reads fails, for example in a short break of the wireless network, the page does not try again:

- Without the target face, the Live view shows no target and no trace until the next session.
- The reads are one group. One failure loses the answers of all reads.
- The top bar shows "10 m Air Pistol" when the list of the targets is missing, also for a rifle session.
- The New session dialog shows an empty target list and no reason.
- When the list of the shooters is missing, the dialog shows "no shooter", but the new session gets the shooter of the last session.
- The page reads one time if the station is a range hub. After a failure, a hub shows the page of a lane until the user loads the page again.

## What Changes

- Before the first answer, the page tells that the station does not answer.
- Each read stands alone, and a failed read starts again after 3 s until it has an answer.
- The page shows the error. The New session dialog shows the error of its lists.
- The page shows the name from the target face or the id of the target when the list is missing. It does not show the name of another target.
- The page does not read the camera settings at its start, because it does not use them there.

## Capabilities

### Modified Capabilities

- `nfr-usability`: new requirement NFR-USA-010.

## Impact

`web/src/App.tsx`, `useNewSession.ts`, `NewSessionDialog.tsx`, `SessionSetupFields.tsx`, `useLoad.ts`, `hub/stationMode.ts`; the same rule for the lists of the hub, History, Settings and Tools; docs/13 §1.2. The API does not change.
