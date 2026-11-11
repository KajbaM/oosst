## Why

Shot review in History is slow. The user must scroll the shot list to find the next shot, and the Replay button scrolls out of view when the table has many metric columns. The History table also has no direction arrow, although the Live table has one. There is no way to delete a saved session.

## What Changes

- Add Previous shot and Next shot controls to the History replay, with keyboard shortcuts. They follow the shot list order and skip deleted shots.
- Keep the row action column (Replay, and Delete/Restore in Live) visible at the right edge of every shot table while the other columns scroll horizontally.
- Show the 8-way direction arrow column `D` in the History shot table. Use the same column set and rendering as the Live shot table (docs/13 §5.3).
- Delete a saved session from History. A confirmation dialog comes first. Then the session is hidden and a 10 s undo toast shows. After that, the station deletes the session, its shots and its streams. The running session cannot be deleted.

Requirement ids: FR-REP-002 (modified), FR-REP-008 (new), FR-REP-009 (new). docs/04 is frozen, so the new ids exist only in OpenSpec.

Out of scope:
- Camera rotation, mirror and roll compensation. The `calibration-versions` change owns them, including manual controls and the oriented preview (task added there).
- Multi-session delete, the Data settings page and backups (FR-SET-009, M8).
- Shot numbering fixes. The `fix-shot-display-numbering` change owns them. Build this change after it, because both change the History shot table.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `replay`: FR-REP-002 (previous and next shot), new FR-REP-008 (delete a saved session), new FR-REP-009 (shot table layout: fixed action column and direction column in every shot table).

## Impact

- `web/src`: `HistoryView.tsx` (use the shared shot table, navigation controls, delete action), `ShotTable.tsx` and `styles.css` (fixed action column), `ReplayTransport.tsx` or a small navigation bar, `shortcuts.ts`, i18n catalogue.
- `crates/oosst-station/src/history`: delete with an undo window for stored sessions, through the existing `discarded` status and `discard_after_utc`.
- REST: `DELETE /api/v1/history/sessions/{id}` and `POST /api/v1/history/sessions/{id}/restore`. Update docs/17 §4.
- docs/13 §6: navigation controls and the delete action.
