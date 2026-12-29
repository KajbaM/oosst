## ADDED Requirements

### Requirement: FR-HUB-012 Print and export of the results
The hub SHALL print the result list that it shows and SHALL save it as a CSV file, with a decimal point or a decimal comma. The print and the file SHALL have the same rows and the same order as the page. The file SHALL have the integer and the decimal totals, and the scores that decide the place.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4, 16 §7 · Origin: change `hub-results-export`, 2026-12-29

#### Scenario: File of a day
- **WHEN** the user shows the results of a day and selects "Results (CSV)" (`web/e2e/hub.spec.ts`)
- **THEN** the browser saves `results-<day>.csv` with a header row and one row for each result, in the order of the ranking

#### Scenario: Decimal comma
- **WHEN** the user selects "Results (CSV, decimal comma)" and a shooter has the name "Ana; Novak" (`web/src/hub/ranking.test.ts`)
- **THEN** the file has a semicolon between the fields, "20,4" for a decimal total, and quotes around the name

#### Scenario: Lane without a shot
- **WHEN** a lane in the list has no scored shot
- **THEN** its row in the file has no place and is after the ranked rows

#### Scenario: Print
- **WHEN** the user prints the results
- **THEN** the paper has a title with the day and the list, and no controls
