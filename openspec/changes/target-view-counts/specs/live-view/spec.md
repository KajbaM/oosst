## MODIFIED Requirements

### Requirement: FR-LIVE-003 Last-shot card, series strip and shot table
The Live view SHALL show a last-shot card with the score, the inner-ten badge, the direction and the aiming time, a series strip with the series total, and a shot table with the Classic columns. Each browser SHALL store its column choice in `oosst.v1.view.live.columns`.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1, §5.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the live session has the shots 10.4 and 10.6 (inner ten), and the metrics of shot 2 have the aiming time 4.2 s
- **THEN** the last-shot card shows "10.6", the X badge, "↙" with "8h" and "4.20", the series strip has 2 shots with the total "21.0" and 1 inner ten, and the shot table has the columns No, D, R, Ts, 10.0%, 10a0%, S1mm/s, S2mm/s and DAmm

#### Scenario: Column choice per browser
- **WHEN** the user adds the column X in "Shot table columns" and then selects "Classic columns"
- **THEN** the X column shows and `oosst.v1.view.live.columns` contains `"x"`, and "Classic columns" removes the X column again

#### Scenario: Last-shot card shows the display number
- **WHEN** the newest valid shot has display_number 3 and record number 4
- **THEN** the last-shot card shows "#03" and the live panel shows "AT SHOT 03"

#### Scenario: Series strip after undo
- **WHEN** the user undoes the last shot of the current series
- **THEN** the series strip shows one shot less and the series total drops by the score of that shot

#### Scenario: Series strip with an excluded shot and a sighter
- **WHEN** a match has a sighter of 5.0, an excluded match shot of 3.0 and match shots of 10.4 and 9.8 (`fr_ses_005_the_series_strip_totals_only_counted_shots`)
- **THEN** the series total and the session total are 20.2, the average is 10.10, and the series has 3 dots
