# Scoring delta: inward-gauging-small-ring

## MODIFIED Requirements

### Requirement: FR-SCO-002 Integer scoring with outward/inward gauging in integer µm
The core SHALL give the integer score `max{ n : d_um ≤ S_n }`, or 0 outside the outermost ring, from the shot distance and the ring radii in integer micrometres, with `S_n = R_n + r_p` for outward gauging and `S_n = R_n − r_p` for inward gauging. A ring with a negative `S_n` SHALL give no score.

Priority: M (Must) · Milestone: M1 · Ref: 07 §4.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core scores the vectors of `data/scoring-test-vectors.json` on the 10 m air rifle target with a 4.5 mm pellet
- **THEN** a shot at 2.5 mm scores 10, at 2.501 mm 9, at 25.0 mm 1 and at 25.001 mm 0 (miss)

#### Scenario: Integer micrometres avoid float errors
- **WHEN** a 10 m air rifle shot is 19.75 mm from the centre
- **THEN** the core gives the integer score 3 and the decimal score 3.1, not 3.0

#### Scenario: Score does not increase with distance
- **WHEN** the property test scores two random distances on each built-in target in the same direction
- **THEN** the shot nearer to the centre never has a lower integer or decimal score

#### Scenario: Inward gauging
- **WHEN** a custom target with the ring radii 5, 15 and 30 mm and inward gauging gets shots with a 4.5 mm projectile (`crates/oosst-core/src/targets.rs`)
- **THEN** a shot at 2.75 mm scores 10, at 2.751 mm 9, at 12.75 mm 9, at 27.75 mm 8 and at 27.751 mm 0 (miss)

#### Scenario: Inward gauging with a ring smaller than the projectile
- **WHEN** a custom target with the ring radii 1, 6 and 11 mm and inward gauging gets shots with a 4.5 mm projectile, with each decimal model (`crates/oosst-core/src/targets.rs`)
- **THEN** no shot scores the ring 10: a shot at 0 mm scores 9 (9.7), at 3.75 mm 9, at 8.75 mm 8 and at 8.751 mm 0 (miss), and the live distance graph has no reference line for the ring 10

### Requirement: FR-SCO-004 Inner-ten rules touch, shot_out and decimal_threshold
The core SHALL set the inner-ten flag only for an integer score of 10, with the rule of the target: `touch` (d ≤ R_inner + r_p), `shot_out` (d ≤ r_p − R_dot) or `decimal_threshold` (tenths ≥ `threshold_tenths`).

Priority: M (Must) · Milestone: M1 · Ref: 07 §4.4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core scores the inner-ten vectors with the default projectiles
- **THEN** the 10 m air pistol (`touch`, Ø 5.0) gives X at 4.75 mm and no X at 4.751 mm, the 10 m air rifle (`shot_out`, dot Ø 0.5) gives X at 2.0 mm and no X at 2.01 mm, and the 25 m precision target gives X at 15.3 mm and no X at 15.301 mm

#### Scenario: Inner ten implies ten
- **WHEN** the property test scores random distances on each built-in target
- **THEN** each shot with the inner-ten flag has the integer score 10, and the decimal score divided by 10 is the integer score

#### Scenario: Rule needs its parameter
- **WHEN** a custom target has the rule `touch` with `reference_diameter_mm` 0, or the rule `decimal_threshold` without `threshold_tenths`
- **THEN** the core refuses the target with an `inner_ten` error

#### Scenario: Decimal threshold
- **WHEN** a custom target with S10 = 7.25 mm has the rule `decimal_threshold` with 105 tenths, and then with 90 tenths (`crates/oosst-core/src/targets.rs`)
- **THEN** with 105, a shot at 2.25 mm (10.5) is an inner ten and a shot at 2.251 mm (10.4) is not; with 90, a shot at 7.25 mm (10.0) is an inner ten and a shot at 7.251 mm (9.9) is not
