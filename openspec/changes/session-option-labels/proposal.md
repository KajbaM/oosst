# Start time in the lists of sessions

## Why

The lists "Compare with" and "Model" of History show only the titles of the sessions. The New session dialog keeps the last title (FR-SES-012), so many sessions have the same title. The user then sees equal entries and cannot select the correct session.

## What Changes

- Each entry shows the title and the local start time of the session.
- Both lists use the same component. It draws the entries again only when the list of sessions changes, so a large library does not make the page slow.

## Capabilities

### Modified Capabilities

- `history`: new requirement FR-HIST-007.

## Impact

`web/src/sessionOption.ts` and `web/src/SessionOptions.tsx` (new), `SessionCompare.tsx`, `ScopeGraphs.tsx`; docs/13 §6. The API does not change.
