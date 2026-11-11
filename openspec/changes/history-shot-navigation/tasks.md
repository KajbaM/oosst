# Tasks

Two pull requests. Start after `fix-shot-display-numbering`, because both change the History shot table.

## 1. Shared shot table (FR-REP-009)

- [x] 1.1 Add vitest `fr_rep_009_history_and_live_use_the_same_columns` and a Playwright test that the History table shows the D arrow for a shot at (3, 3) mm and that the Replay button stays visible after a horizontal scroll. Verify: they fail on the current code.
- [x] 1.2 Add a read-only mode, a selected-row highlight and the optional columns time and inner ten to `ShotTable.tsx`. Use it in `HistoryView.tsx` and delete the separate History table markup. Verify: tests 1.1 pass.
- [x] 1.3 Make the action column sticky at the right edge with the panel background token. Verify: the Playwright scroll check passes in Live and History.

## 2. Previous and next shot (FR-REP-002)

- [x] 2.1 Add vitest for the navigation order (skips deleted shots, disabled at the ends) and a Playwright test that clicks Next and Previous and presses PageDown and PageUp in History. Verify: they fail first.
- [x] 2.2 Add Previous shot and Next shot buttons next to the History replay transport, and the PageUp and PageDown shortcuts with help-overlay entries. Select and scroll the row into view. Verify: tests 2.1 pass.

## 3. Delete a saved session (FR-REP-008)

- [x] 3.1 Add station tests `fr_rep_008_*`: delete hides the session, restore within 10 s brings it back with all rows, the timer deletes it after 10 s, the current session gives 409, and a restart in the window deletes it. Verify: they fail first.
- [x] 3.2 Add `DELETE /api/v1/history/sessions/{id}` and `POST /api/v1/history/sessions/{id}/restore` on the history writer, with the old status kept for restore and a writer timer for expired rows. Update docs/17 §4 and docs/16 if a column is added. Verify: tests 3.1 pass.
- [x] 3.3 Add the Delete session action in History with a confirmation dialog and a 10 s undo toast. Verify: Playwright test deletes, undoes, deletes again and checks the session is gone after 10 s.

## 4. Verification

- [x] 4.1 Update docs/13 §6 for the navigation controls, the shortcuts and the delete action. Verify: doc review.
- [x] 4.2 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run lint`, `npm --prefix web run typecheck` and `npm --prefix web run e2e`. Verify: all pass.
- [x] 4.3 Run `openspec validate --all --strict`. Verify: it passes.
