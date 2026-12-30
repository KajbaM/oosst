## MODIFIED Requirements

### Requirement: FR-PAR-005 scope graphs
History SHALL show, for the shots of the statistics scope, the scope graphs Distance (mean R, X, Y), Coordination, Shift, Speed, Intervals and Probability, with scope-averaged curves and estimates from the core (docs/11 §5). A mean curve SHALL have no value where fewer than half of the shots have a sample.

Priority: M (Must) · Milestone: M8 · Ref: 11 §5 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Mean distance curve
- **WHEN** two shots are each stationary for 2 s before the shot, one at (1, 0) mm and one at (3, 0) mm
- **THEN** the mean R curve is 2.0 at each offset from −2000 to 0 ms, and n is 2 at each of these offsets

#### Scenario: Shots without samples at an offset
- **WHEN** one shot has samples from −2000 ms and the other only from −500 ms
- **THEN** the mean at −1000 ms uses only the first shot, and n is 1 there

#### Scenario: Few shots at the edge of the window
- **WHEN** one of three shots has samples at −1000 ms (`crates/oosst-core/src/metrics/scope.rs`)
- **THEN** the mean curves and the mean shift curve have no value there, and n is 1

#### Scenario: A trace that ends one frame early
- **WHEN** the last samples of three shots are at 500, 490 and 480 ms, with a sample each 10 ms (`crates/oosst-core/src/metrics/scope.rs`)
- **THEN** n is 3 at each offset, and the mean uses all three shots up to 500 ms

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
- **WHEN** the user opens the scope graphs panel and selects each tab
- **THEN** the panel shows the Distance, Coordination, Shift, Speed, Intervals and Probability graph for the statistics scope

#### Scenario: Session with a target swap
- **WHEN** a session has shot 1 on the precision target and shots 2 and 3 on the rapid fire target, the user opens the Probability graph, and then selects shot 1 (`web/src/historyLoads.test.tsx`)
- **THEN** the graphs first use shots 2 and 3 with the rapid fire target, then shot 1 with the precision target, and name the target
