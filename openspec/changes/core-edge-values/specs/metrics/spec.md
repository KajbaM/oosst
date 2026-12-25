## MODIFIED Requirements

### Requirement: FR-MET-006 Correlation analysis between any two metrics
The system SHALL compute, for two lists of paired values, n, the Pearson correlation r, the least-squares slope and intercept, and the two-sided p-value of r (t-test with df = n − 2). The values other than n SHALL be `null` when n is below the minimum n (`analysis.min_n_correlation`, default 5) or when a list has no variance. The UI SHALL read these values from the core through WASM.

Priority: M (Must) · Milestone: M8 · Ref: 11 §5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Reference vector (MV8)
- **WHEN** x = [1, 2, 3, 4, 5] and y = [2, 4, 5, 4, 5] with a minimum n of 5
- **THEN** n = 5, r = 0.7746 ± 0.0001, slope = 0.6, intercept = 2.2 and p = 0.124 ± 0.001

#### Scenario: Too few pairs
- **WHEN** x and y have 4 pairs and the minimum n is 5
- **THEN** n = 4 and r, slope, intercept and p are `null`

#### Scenario: No variance
- **WHEN** every x value is the same
- **THEN** r, slope, intercept and p are `null`

#### Scenario: Equal values with a rounded mean
- **WHEN** every x value or every y value is 0.1 and there are 6 pairs, so the calculated mean is not exactly 0.1
- **THEN** r, slope, intercept and p are `null`

#### Scenario: Pairs with a missing value
- **WHEN** a pair has a `null` or non-finite value in x or y
- **THEN** the pair is not used, and n counts only the complete pairs

#### Scenario: WASM export
- **WHEN** the web client calls `correlation_json` with two JSON arrays and a minimum n
- **THEN** it gets the same values as the core function, as JSON
