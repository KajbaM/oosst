## Context

- The Live shot table is `web/src/ShotTable.tsx`. It has the docs/13 §5.3 columns, including `D` (direction arrow), per-client column choice and row actions.
- The History shot table is separate markup in `web/src/HistoryView.tsx` (~505-555). It has fixed columns, no `D` column, and the Replay button in the last column. The `.table-scroll` container (styles.css ~989) scrolls the whole table, so the last column moves out of view.
- History replay uses `ReplayTransport`. A shot is selected by `setShotNumber(record number)`.
- The station already has a deferred delete: a `discarded` session keeps `discard_after_utc`. History queries skip it. At startup the station deletes every discarded session (history/mod.rs ~380). Today only `session.discard` sets it, for the current session.

## Goals / Non-Goals

**Goals:**
- One shot table component for Live and History.
- Reuse the discard mechanism for History delete.

**Non-Goals:**
- Bulk delete, retention rules and backups (M8, M9).

## Decisions

1. **History uses `ShotTable`.** Add a read-only mode (no Delete/Restore) and a selected-row highlight. The History-only columns (time, inner ten) become optional built-in columns. Alternative: add `D` to the History markup. Rejected, because two tables drift, and the numbering fix would also need two edits.
2. **Fixed action column with CSS `position: sticky; right: 0`.** The action cells get the panel background token, so the scrolled cells do not show through. Alternative: move actions to the left. Rejected, because docs/13 §5.3 starts with No and D.
3. **Navigation order is the table order of valid shots.** Previous and Next use the shot list sorted by time, skip `deleted` shots, and keep the replay mode (playing or paused). Keys: `PageUp` and `PageDown` (not used in docs/13 §5.1; `,` `.` `[` `]` are taken). Add them to the help overlay and the configurable shortcuts.
4. **Delete through the history writer.** `DELETE /api/v1/history/sessions/{id}` sets `status='discarded'` and `discard_after_utc = now + 10 s` on the writer thread. `POST /api/v1/history/sessions/{id}/restore` within the window puts the earlier status back, so the session row must keep it (`status_before_discard` column or the snapshot status). A writer timer deletes expired rows. The startup purge stays for crashes. The station refuses the current session with 409.
5. **Old status on undo.** Store the status before the delete in the snapshot JSON field that already holds the session state, so no schema change is needed. If the snapshot cannot hold it, add a column by migration and update docs/16.

## Risks / Trade-offs

- [Sticky cells hide content on very narrow phones] → The action column holds one icon button (about 32 px), and the table already scrolls.
- [Timer delete runs while the user browses that session] → The UI hides the session at once and closes its detail view. The restore endpoint returns 404 after the delete.
- [Shortcut conflicts] → PageUp and PageDown act only when History has focus and no input field has focus.
