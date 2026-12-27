## MODIFIED Requirements

### Requirement: FR-SCO-010 Both integer and decimal values stored for every shot
The station SHALL store the integer and the decimal score (tenths) of every shot. Each browser SHALL select its score display, decimal or integer (`oosst.v1.view.live.score_mode`), with a switch in Live, Coach, History, the hub and Settings. The scores, totals, averages and bests SHALL follow it. In the integer mode the core SHALL compute them from whole points.

Priority: M (Must) · Milestone: M1 · Ref: 07 §1, 13 §1.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the live view shows a series with the shots 10.4 and 10.6 and the user presses D
- **THEN** the last-shot card changes from "10.6" to "10" and the series total from "21.0" to "20"

#### Scenario: Both values in storage
- **WHEN** the station stores a shot
- **THEN** the `shot` table row has `score_int` and `score_tenths`, and both columns are NOT NULL

#### Scenario: Whole points in the statistics
- **WHEN** a session has a first series with 10.9 and 9.9 and a second series with 10.0 and 10.1, and the user selects "Integer"
- **THEN** the series show 19 and 20, the best series changes from the first to the second one, and the average is 9.75

#### Scenario: Integer bests
- **WHEN** session A has the total 195.9 (188 points), session B has the total 195.0 (190 points), and the user selects "Integer" in History → Progress
- **THEN** the best total changes from 195.9 of session A to 190 of session B

#### Scenario: One switch for all views
- **WHEN** the user selects "Integer" in the Live view and then opens History
- **THEN** the switch of History shows "Integer", and the session list, the statistics and the shot table show whole points
