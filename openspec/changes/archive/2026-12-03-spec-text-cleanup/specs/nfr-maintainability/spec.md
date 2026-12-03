## MODIFIED Requirements

### Requirement: NFR-MAIN-004 CI on Windows and Linux runs every gate on every pull request
CI SHALL run every gate (the Rust gates, the web gates and the Playwright suite) on Windows and Linux for every pull request. A failed gate SHALL block the merge.

Priority: M (Must) · Milestone: - · Ref: 19 §1 · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the test reads `.github/workflows/ci.yml` (`xtask/src/release.rs`, `nfr_main_004_ci_runs_every_gate_on_windows_and_linux_for_pull_requests`)
- **THEN** the workflow runs on `pull_request`, its test job has the OS matrix `ubuntu-22.04` and `windows-latest`, and the job runs `cargo xtask ci`, `cargo xtask web` and `npm --prefix web run e2e`

#### Scenario: A Windows failure blocks the merge
- **WHEN** a gate fails on `windows-latest` in a pull request
- **THEN** the pull request cannot merge

## RENAMED Requirements

- FROM: `### Requirement: NFR-MAIN-005 The spec in /docs is updated in the same pull request as the…`
- TO: `### Requirement: NFR-MAIN-005 Spec update in the same pull request`
