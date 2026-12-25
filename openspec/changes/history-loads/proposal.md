## Why

The History view read its data in 11 places, each with its own code. The tests found five defects:

- To open one stored session, the view asked the station for the metrics of all shots two times and for the list of the sessions three times.
- The error of one shot stayed after another shot loaded correctly.
- When the list of the episodes did not load, the panel said "This session has no non-shot episodes."
- With an empty library, the error of a failed read stayed after a good refresh.
- A refresh, a correction and an excluded shot removed the complete session from the page until the answer.

The view also showed the marks and the correction point of the former session or shot for one frame.

## What Changes

- The reads of History use `useLoad` (change `view-loads`).
- The metrics follow the session detail, so the station computes them once. The graphs and the comparison use the session list of the view.
- `useStateOf` holds a state that belongs to one session or shot. It replaces 8 effects that removed the old value after the first render.
- A failed read of an episode, of the overlay traces, of the scope graphs and of the model session shows its error.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `replay`: FR-REP-001 has three more scenarios.

## Impact

- `web/src`: `HistoryView.tsx`, `ScopeGraphs.tsx`, `SessionCompare.tsx`, `Recalibrate.tsx`, `EpisodeList.tsx`, `recordedShot.ts` and `recordedEpisode.ts` have about 120 lines less. No change of the API.
