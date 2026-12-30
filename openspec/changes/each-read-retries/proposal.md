# Each failed read of the page starts again

## Why

`first-reads-retry` gave a new try to ten reads of the page. About thirty other reads show the error and stop, for example the notes and the metrics of the session, the comparison data of the share image, and the lists in Settings. The user must then close and open the view.

## What Changes

- `useLoad` starts each failed read again after 3 s, until it gets an answer. A view does not ask for it.
- The notes of a session use `useLoad`, so their read has the same rule and the same time limit.

## Capabilities

### Modified Capabilities

- `nfr-usability`: NFR-USA-010 applies to each view.

## Impact

`web/src/useLoad.ts`, `web/src/notes.ts` and the views that asked for the new try. No change of the station.
