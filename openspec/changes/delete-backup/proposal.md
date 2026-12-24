## Why

Each backup is a complete copy of the library. The station deletes old automatic backups, but manual and safety backups stay for all time. The station writes a safety backup before each restore and each "Delete all sessions". The user could not delete a backup in the browser, so on a Raspberry Pi without a screen the backups can fill the microSD card.

## What Changes

- Settings → Station → Data has a "Delete" button for each backup, with a confirmation.
- The Data page shows the free space.
- The station writes no second automatic backup on a day when the user deletes the first one.

## Capabilities

### Modified Capabilities
- `settings`: FR-SET-009 has the free space and the scenario "Delete a backup".

## Impact

New route `DELETE /api/v1/data/backups/{name}` (owner), `history/backups.rs`, `data_api.rs`, `DataSettings.tsx`.
