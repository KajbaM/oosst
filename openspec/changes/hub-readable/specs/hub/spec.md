## ADDED Requirements

### Requirement: FR-HUB-027 Readable tiles and results
The tile of a lane SHALL show the black area of the target, and the complete mark of the last shot when this shot is on the card outside of the black area. The ranking of the present sessions SHALL leave out a lane without a session, SHALL tell when no lane has a session, and SHALL keep the total on the screen of a phone.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4 · Origin: change `hub-readable`, 2026-12-30

#### Scenario: Shot in the black area
- **WHEN** the last shot of a lane is a ten (`web/src/hub/hubModel.test.ts`)
- **THEN** the tile shows the black area and a part of the card around it, with the same size for each such shot

#### Scenario: Shot outside of the black area
- **WHEN** the last shot is on the edge of the card
- **THEN** the complete mark of the shot is in the tile

#### Scenario: Lane without a session
- **WHEN** one lane has a session that waits for Start, one lane has no session, and one lane has no connection since the start of the page (`web/src/hub/ResultsView.test.tsx`)
- **THEN** the view Results shows one table with one row

#### Scenario: Ranking on a phone
- **WHEN** the view Results shows at a width of 390 px (`web/e2e/hub.spec.ts`)
- **THEN** the complete total of each row is on the screen, and the other columns scroll to the side below it
