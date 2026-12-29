## ADDED Requirements

### Requirement: FR-HUB-017 Paste a start list
The hub SHALL fill the shooter fields of the selected lanes from a pasted list with one row for each lane. Rows that start with a lane number SHALL go to this lane; other rows SHALL go to the lanes in order. The hub SHALL show each name that has no selected lane.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4 · Origin: change `hub-paste-names`, 2026-12-29

#### Scenario: Column of names
- **WHEN** the user copies a column with 3 names from a spreadsheet and pastes it into the field of the first of 2 selected lanes (`web/src/hub/RangeBar.test.tsx`)
- **THEN** the 2 fields have the first 2 names, and the page shows the third name as a name without a lane

#### Scenario: Lane numbers
- **WHEN** each pasted row starts with a lane number (`web/src/hub/rangeModel.test.ts`)
- **THEN** each name goes to the lane with this number, also when the rows are not in order

#### Scenario: One name
- **WHEN** the user pastes a text of one line
- **THEN** only the field of the paste changes
