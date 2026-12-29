## ADDED Requirements

### Requirement: FR-HUB-016 Wall display of the results
The hub SHALL show the results without controls in full screen, with the title and the time of day. A list that is longer than the screen SHALL turn its pages, so that each row shows completely without a user action.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4 · Origin: change `hub-wall-display`, 2026-12-29

#### Scenario: Long list
- **WHEN** the wall display has more rows than the screen (`web/e2e/hub.spec.ts`, `web/src/hub/wallPages.test.ts`)
- **THEN** every 10 s it shows the next page, which starts with the first row that was not complete, and after the last row it starts again

#### Scenario: Short list
- **WHEN** all rows fit on the screen
- **THEN** the list does not move

#### Scenario: Close
- **WHEN** the user presses Escape or clicks the close button (`web/src/hub/WallDisplay.test.tsx`)
- **THEN** the view Results with its controls shows again
