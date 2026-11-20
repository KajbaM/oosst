## ADDED Requirements

### Requirement: FR-PAR-005 SCATT analysis graphs
History SHALL show, for the shots of the statistics scope, the SCATT graphs Distance (mean R, X, Y), Coordination, Shift, Speed, Intervals and Probability, with scope-averaged curves and estimates from the core (docs/11 §5).

Priority: M (Must) · Milestone: M8 · Ref: 11 §5 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Mean distance curve
- **WHEN** two shots are each stationary for 2 s before the shot, one at (1, 0) mm and one at (3, 0) mm
- **THEN** the mean R curve is 2.0 at each offset from −2000 to 0 ms, and n is 2 at each of these offsets

#### Scenario: Shots without samples at an offset
- **WHEN** one shot has samples from −2000 ms and the other only from −500 ms
- **THEN** the mean at −1000 ms uses only the first shot, and n is 1 there

#### Scenario: Mean shift curve
- **WHEN** the shift curves of two shots score 109 and 101 at Δ = −500 ms
- **THEN** the mean shift curve is 105 (10.5) at Δ = −500 ms

#### Scenario: Probability without dispersion
- **WHEN** σ_ammo is 0 and the scope has shots that score 10, 10 and 9
- **THEN** the expected total is 29.0, and the shares are 10: 66.7 % and 9: 33.3 %

#### Scenario: Probability is deterministic
- **WHEN** the probability is computed two times with σ_ammo = 2 mm and 10 000 samples per shot
- **THEN** both results are the same (A15)

#### Scenario: Graph tabs
- **WHEN** the user opens the SCATT graphs panel and selects each tab
- **THEN** the panel shows the Distance, Coordination, Shift, Speed, Intervals and Probability graph for the statistics scope
