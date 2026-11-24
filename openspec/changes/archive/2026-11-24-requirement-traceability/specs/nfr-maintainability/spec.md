## MODIFIED Requirements

### Requirement: NFR-MAIN-002 Line coverage of oosst-core ≥ 85 %
The line coverage of `oosst-core` SHALL be at least 85 %. Every requirement SHALL have an automated test or a manual check in the release checklist (docs/19 §5). CI SHALL report the requirements without a test and SHALL fail when the number of such **Must** requirements grows.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the CI workflow runs on Linux (`.github/workflows/ci.yml`)
- **THEN** `cargo xtask coverage` runs `cargo llvm-cov -p oosst-core --fail-under-lines 85`, and `cargo xtask ci` fails when more **Must** requirements are without a test than `LIMIT` in `xtask/src/traceability.rs`

#### Scenario: Requirement without a test
- **WHEN** a spec has FR-A-001 to FR-A-004, a Rust file has `fr_a_001_works`, a web test names "FR-A-0031", and `RELEASING.md` names FR-A-004 (`xtask/src/traceability.rs`)
- **THEN** the report lists FR-A-002 and FR-A-003 as without a test, and the priority of each id comes from its `Priority:` line
