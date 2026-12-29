## ADDED Requirements

### Requirement: FR-HUB-009 Ranking of the lanes
The hub SHALL show a view with the ranking of the present sessions of the lanes for each discipline, in text that is readable on a screen on the range. The ranking SHALL use the selected decimal or integer scores. Equal totals SHALL follow the ISSF rule 6.15.1, and the view SHALL show the step that decided the place.

Priority: S (Should) · Milestone: - · Ref: 12 §7a, 13 §5.4 · Origin: project owner request, 2026-12-29

#### Scenario: Equal integer totals
- **WHEN** two lanes have the same integer total and lane 2 has one more inner ten (`crates/oosst-core/src/session/ranking.rs`, `web/src/hub/ranking.test.ts`)
- **THEN** lane 2 has place 1, and the row of lane 1 has place 2 with "by inner tens"

#### Scenario: Equal decimal totals
- **WHEN** two lanes have the same decimal total and the same series, lane 1 has more inner tens, and lane 2 has the better last shot
- **THEN** lane 2 has place 1, because the decimal rule does not use the inner tens

#### Scenario: Equal in all steps
- **WHEN** two lanes with place 2 are equal in all steps of the rule
- **THEN** both have place 2, and the next lane has place 4

#### Scenario: Two disciplines
- **WHEN** 3 lanes shoot air pistol and 1 lane shoots air rifle, and one air pistol lane has no shot
- **THEN** each discipline has its own ranking, and the lane without a shot has no place and is last
