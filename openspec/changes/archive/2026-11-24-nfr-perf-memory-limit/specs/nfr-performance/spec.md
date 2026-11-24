## MODIFIED Requirements

### Requirement: NFR-PERF-004 Station resident memory ≤ 300 MB in steady state
The station SHALL keep its resident memory at or below 300 MB in steady state. The resident memory SHALL grow by 50 MB or less over a 2-hour session.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the soak (`crates/oosst-station/tests/soak.rs`) runs a simulated camera session at 250 fps with two clients, after a warm-up
- **THEN** the resident memory (`VmRSS`) at the start and at the end of the soak is at most 307 200 kB, and it grows by less than 51 200 kB

#### Scenario: Nightly 2-hour soak
- **WHEN** the nightly workflow runs the soak with `OOSST_SOAK_SECONDS=7200` in release mode
- **THEN** the same limits apply over the 2 hours
