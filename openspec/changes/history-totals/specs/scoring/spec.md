## MODIFIED Requirements

### Requirement: FR-SCO-005 Integer and tenths totals per scope
The core SHALL sum the counted values (`counted_int`, `counted_tenths`) of the shots into integer totals and integer-tenths totals per shot kind, per series, per phase and for the session.

Priority: M (Must) · Milestone: M1 · Ref: 07 §4.5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a 10 m air rifle qualification has the sighter 10.4 and the match shots 10.9, 10.1 and 9.8
- **THEN** the match totals are 308 tenths and 29 points with 1 inner ten, the sighter total is 104 tenths, and the phase totals of the match phase count 3 match shots

#### Scenario: Series totals
- **WHEN** a 10 m air pistol qualification has 60 match shots that each score 9 (9.5)
- **THEN** the core makes 6 series rows of 10 shots with 90 points each, and the match total is 540 points and 5700 tenths

#### Scenario: Totals in the live view
- **WHEN** a free-training session has 10 simulated shots (E2E-01)
- **THEN** the practice totals in the snapshot are the sums of the valid shot scores, and the summary shows the same total in tenths

#### Scenario: Result of a session in History
- **WHEN** a session has 3 sighters and 12 match shots, and 1 match shot counts as 0 because it is out of its window
- **THEN** the session list, the progress values and the report have 12 shots and the total of the 11 other match shots, in the series of the session
