# Proposal: progress-local-day

## Why

The Progress tab grouped the sessions by the UTC day, but the date filter and the session list of History use the local day. A session after midnight in Europe counted for the day before. A session in the evening in America counted for the next day, and the calendar did not show it until then.

## What Changes

- The progress chart, the personal bests and the training calendar use the local day of the start of a session. "Today" of the calendar is the local day too.

## Capabilities

### Modified Capabilities

- `history`: FR-HIST-004.

## Impact

- `web`: `progressData.ts`, `ProgressPanel.tsx`. The route `GET /api/v1/history/progress` does not change.
- `docs/design/11` §6.
