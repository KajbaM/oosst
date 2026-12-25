## MODIFIED Requirements

### Requirement: NFR-MAIN-004 CI on Windows and Linux runs every gate on every pull request
CI SHALL run every gate (the Rust gates, the web gates and the Playwright suite) on Windows and Linux for every pull request. A gate that fails or does not run SHALL block the merge.

Priority: M (Must) · Milestone: - · Ref: 19 §1 · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the test reads `.github/workflows/ci.yml` (`xtask/src/release.rs`, `nfr_main_004_ci_runs_every_gate_on_windows_and_linux_for_pull_requests`)
- **THEN** the workflow runs on `pull_request`, its jobs `checks`, `rust-tests`, `build` and `e2e` have the systems `ubuntu-22.04` and `windows-latest`, and they run `cargo xtask ci checks`, `cargo xtask ci tests`, `cargo xtask web` and the two parts of the Playwright suite

#### Scenario: A Windows failure blocks the merge
- **WHEN** a gate fails on `windows-latest` in a pull request
- **THEN** the pull request cannot merge

#### Scenario: A gate that did not run blocks the merge
- **WHEN** the job `build` fails, so the jobs `e2e` do not run
- **THEN** the required checks `test (ubuntu-22.04)` and `test (windows-latest)` run and fail

#### Scenario: Tests of two workers
- **WHEN** two Playwright workers run tests at the same time (`web/playwright.config.ts`)
- **THEN** each worker has its own station with its own settings and library, so a session of one test does not change the other test

#### Scenario: Caches of pull requests
- **WHEN** a job of a pull request ends
- **THEN** it saves no Rust build cache, so the caches of `main` stay in the repository (`nfr_main_004_only_main_saves_the_build_caches`)
