# One session for each use of the New session dialog

## Why

"Create session" was not disabled while the station made the session. A double click sent two requests. The first one started the session. The second one got the error "End the active session before creating another", and the user saw this error although all was correct. All other forms of the UI have this protection.

The state and the form of the dialog were a part of `App.tsx` (1675 lines), so the defect was hard to see.

## What Changes

- The dialog sends one request until the station answers.
- The dialog is a component with its own state: `NewSessionDialog.tsx` and `useNewSession.ts`. The rest of its behaviour does not change.

## Capabilities

### Modified Capabilities

- `sessions`: new requirement FR-SES-014.

## Impact

`web/src/App.tsx`, `NewSessionDialog.tsx`, `useNewSession.ts`; docs/13 §4. The API does not change.
