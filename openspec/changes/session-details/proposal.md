# Correct the details of a session

## Why

FR-SES-008 lets the user change the title, the notes, the tags and the conditions after the end of a session. The station has the route, but the UI has no control for it. The user can never correct the shooter of a session, on a station or on the hub. A wrong name in the start list of the hub then stays in the History and in the progress of the wrong person.

## What Changes

- The History gets the button "Edit details" with the name, the shooter, the notes, the tags and the conditions of a session.
- `PATCH /api/v1/sessions/{id}` also changes the shooter.
- The Settings of the hub show the shooters of the hub, so the user can correct a name with a typing error.
- A session that the hub opens has the name of the shooter on the hub. Before, a lane that already had the shooter used its old name.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `sessions`: new requirement FR-SES-013.

## Impact

`crates/oosst-station/src/sessions_api.rs`, `history/metadata.rs`, `session_actor/`, `session_shooter.rs`, `web/src/SessionDetailsDialog.tsx` (new), `HistoryView.tsx`, `hub/HubView.tsx`, docs/13 §6, docs/16 §4.3, docs/17 §4.4, the user documentation. The library format does not change.
