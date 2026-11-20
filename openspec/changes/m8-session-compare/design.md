# Design

## Context

- `session_statistics_json(shots, rows)` gives the docs/11 §4 values of a set of shots (`m8-session-info`).
- History loads the open session's detail and metric rows; `GET /api/v1/history/sessions/{id}` and `…/metrics` serve any session.
- `ScopeGraphs` holds its model id in its own state (`m8-model-compare`).

## Decisions

1. **Data.** `web/src/sessionCompare.ts` builds the comparison rows from two `SessionStatistics` values and the visible metric keys: `{key, label, a, b, diff}` with `diff = a − b` (null when one side is null). Pure and tested.
2. **Panel.** `SessionCompare.tsx` lists the other saved sessions, loads the detail and the metric rows of the selected one, calls `session_statistics_json` for both, and renders the rows. Statistics of the open session use all its valid shots, not the statistics scope.
3. **Model link.** The model id moves up to `HistoryView`; `ScopeGraphs` gets `modelId` and `onModelId` props. "Use as model" sets it.
4. **No new ADR.**
