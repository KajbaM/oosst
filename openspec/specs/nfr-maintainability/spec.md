# NFR Maintainability Specification

## Purpose
Rules that keep the code base maintainable: the pure core, test coverage, defaults defined once, CI gates, spec updates, determinism and neutral names. Contributor rules: `AGENTS.md`; quality gates: `docs/design/19-testing-and-quality.md`.

## Requirements

### Requirement: NFR-MAIN-001 All domain logic lives in oosst-core (pure, deterministic, no unsafe)
The domain rules SHALL be in `oosst-core`. The core SHALL forbid `unsafe` code, SHALL compile for `wasm32-unknown-unknown`, and SHALL have no I/O dependency. The station and the UI (through `oosst-wasm`) SHALL call the core for domain rules.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `cargo xtask ci` runs
- **THEN** it runs `cargo clippy -p oosst-core --target wasm32-unknown-unknown -- -D warnings`, and it fails for a warning or a build error

#### Scenario: No unsafe code and no I/O in the core
- **WHEN** `cargo xtask ci` runs the core purity gate (`xtask/src/core_purity.rs`)
- **THEN** it fails when `crates/oosst-core/src/lib.rs` lacks `#![forbid(unsafe_code)]`, when a normal dependency is not `libm`, `serde`, `serde_json`, `schemars`, `rand_chacha` or `rand_core`, or when core code outside the tests uses `std::fs`, `std::thread`, `std::process`, `std::env`, `SystemTime`, `Instant::now` or a socket type

#### Scenario: Determinism rules are lint errors
- **WHEN** code calls a method of the `disallowed-methods` list in `clippy.toml` (for example `f64::sin`, `f64::powf` or `f64::mul_add`), or uses `std::collections::HashMap` or `HashSet`
- **THEN** clippy refuses it with the `clippy.toml` reason (use `libm`, no FMA, use `BTreeMap` or `BTreeSet`)

### Requirement: NFR-MAIN-002 Line coverage of oosst-core ≥ 85 %
The line coverage of `oosst-core` SHALL be at least 85 %. Every requirement SHALL have an automated test or a manual check in the release checklist (docs/19 §5). CI SHALL report the requirements without a test and SHALL fail when the number of such **Must** requirements grows.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the CI workflow runs on Linux (`.github/workflows/ci.yml`)
- **THEN** `cargo xtask coverage` runs `cargo llvm-cov -p oosst-core --fail-under-lines 85`, and `cargo xtask ci` fails when more **Must** requirements are without a test than `LIMIT` in `xtask/src/traceability.rs`

#### Scenario: Requirement without a test
- **WHEN** a spec has FR-A-001 to FR-A-004, a Rust file has `fr_a_001_works`, `nfr_a_002_other` and `x_fr_a_003_joined`, a web test names "FR-A-0031", and `RELEASING.md` names FR-A-004 (`xtask/src/traceability.rs`)
- **THEN** the report lists only FR-A-002 as without a test (`nfr_a_002` is another id), and the priority of each id comes from its `Priority:` line

### Requirement: NFR-MAIN-003 Defaults defined once (settings schema)
Each setting default SHALL be defined once, in the core settings schema. Other structs and the UI SHALL take the default from the schema (the UI through the generated JSON Schema) and SHALL NOT restate it.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `cargo test --workspace` runs the `xtask` test `nfr_main_003_defaults_defined_once`
- **THEN** the test fails for each `display`, `analysis`, `camera` or `preview` default that a Rust `impl Default`, a `default_<name>()` function, a `useViewSetting(…, <literal>)` call or a `?? <literal>` fallback in `web/src` restates outside the schema

#### Scenario: Defaults defined once
- **WHEN** the display, analysis or camera settings need a default value
- **THEN** the value comes from the core settings schema, and no other struct defines the same default

#### Scenario: Stored display settings
- **WHEN** a stored display preference has no value for a field, or a value outside the schema range
- **THEN** `DisplaySettings::from_stored` uses the schema default for that field and keeps the other stored fields

#### Scenario: Generated schema is current
- **WHEN** `cargo xtask ci` runs and `web/src/generated/settings.schema.json` differs from the schema of the core
- **THEN** the gate fails with "is stale; run `cargo xtask schema`"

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

### Requirement: NFR-MAIN-005 Spec update in the same pull request
The spec (`openspec/specs/` and `docs/design/`) SHALL be updated in the same pull request as the behaviour change. CI SHALL fail when the settings schema and appendix A disagree, when the command permissions and `17` §3.7 disagree, when the OpenSpec specs are not valid and when the placeholder scenarios grow.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `cargo xtask ci` runs its tests (`xtask/src/settings_check.rs`, `crates/oosst-station/src/access.rs`)
- **THEN** `m0_appendix_a_matches_the_settings_schema` fails when a setting has another scope or apply value in appendix A or is missing from one side, and `fr_net_003_permission_table_matches_docs_17` fails when a command or its roles differ between `access::COMMANDS` and the `17` §3.7 table

#### Scenario: The placeholder scenarios do not grow
- **WHEN** the report counts the requirements with the placeholder scenario, and `cargo xtask ci` runs the ratchet (`xtask/src/placeholders.rs`)
- **THEN** a requirement with two placeholder THEN lines counts once, a requirement with a concrete THEN line does not count, and the ratchet fails when the count is more than `LIMIT`

#### Scenario: CI validates the OpenSpec specs
- **WHEN** a pull request runs CI (`.github/workflows/ci.yml`, job `openspec`)
- **THEN** the job runs `openspec validate --all --strict` and fails on a spec that is not valid

#### Scenario: Knowledge in one home
- **WHEN** a pull request adds a rule, a formula or an open question
- **THEN** it is added only in its home of the root `AGENTS.md` table, and other places link to it

#### Scenario: A pull request changes product code and no spec
- **WHEN** the CI job `changelog` checks the changed files of a pull request (`tools/ci/check-pr-files.sh spec`, `xtask/src/pr_files.rs`)
- **THEN** it fails when the pull request changes `crates/*/src`, `web/src` or `data` and no file in `openspec/specs/`, `openspec/changes/` or `docs/design/`, except when only test files or generated files change or when the pull request has the label `no-spec`

### Requirement: NFR-MAIN-006 Recomputation is deterministic
The same inputs and the same core version SHALL give identical derived data on each platform, native and WASM, following the determinism rules in `14` §1, principle 8.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `cargo xtask crosscheck` runs (in `cargo xtask ci` when `wasm-pack` and `node` are installed, and in the nightly workflow)
- **THEN** the corpus (luma, synth, detectors, fusion, tracker, scoring, metrics, stream) gives the same 8 FNV-1a section digests in the wasm32 build and in the native build, and the command fails for a difference

#### Scenario: Recompute twice
- **WHEN** the recompute job runs a second time on an ended session with the same control time
- **THEN** `changed_shots` is empty, the stored shots do not change, and `computed_with` is the core version

### Requirement: NFR-MAIN-007 No commercial product names in the repository
Tracked files SHALL NOT contain the name of a commercial shooting-training or scoring product from the deny list in `xtask`. Features SHALL use neutral, descriptive terms. CI SHALL fail when a deny-listed name appears.

Priority: M (Must) · Milestone: M9 · Ref: AGENTS.md · Origin: project owner request, 2026-11-20

#### Scenario: Clean repository
- **WHEN** CI runs `cargo xtask names` on the repository
- **THEN** it finds no deny-listed name and passes

#### Scenario: A new occurrence
- **WHEN** a pull request adds a deny-listed name to a file
- **THEN** `cargo xtask names` fails and names the file and the line

#### Scenario: Old stored setting
- **WHEN** a client loads stored settings with the old time-colour preset value (`<brand>_classic`)
- **THEN** the station reads it as `oosst_default` (the `classic` preset is removed, `21` Q-UX-2) and saves `oosst_default` from then on

### Requirement: NFR-MAIN-008 Tagged releases are built by CI
A tag `vX.Y.Z` (or `vX.Y.Z-rc.N`) SHALL start a release workflow that checks the tag against the workspace version, runs all gates, builds every release artifact on its platform, and creates a draft release with the changelog section, checksums, SBOM and licence notices.

Priority: M (Must) · Milestone: M9 · Ref: 19 §8 · Origin: project owner request, 2026-11-20

#### Scenario: Matching tag
- **WHEN** the maintainer pushes the tag `v1.0.0` on a commit whose workspace version is 1.0.0
- **THEN** the workflow creates a draft release "OOSST 1.0.0" with the artifacts of NFR-INST-007 and the `CHANGELOG.md` section of 1.0.0

#### Scenario: Wrong tag
- **WHEN** the tag is `v1.0.1` and the workspace version is 1.0.0
- **THEN** the workflow fails before the build and names both versions

### Requirement: NFR-MAIN-009 One version and a changelog
All crates and the web package SHALL have the same SemVer version, set by `cargo xtask version`, and `CHANGELOG.md` SHALL have a section for each release.

Priority: M (Must) · Milestone: M9 · Ref: 19 §8 · Origin: project owner request, 2026-11-20

#### Scenario: Version bump
- **WHEN** the maintainer runs `cargo xtask version 1.1.0`
- **THEN** every `Cargo.toml` of the workspace and `web/package.json` have 1.1.0, and `CHANGELOG.md` gets a section 1.1.0 from "Unreleased"

### Requirement: NFR-MAIN-010 Release checklist with manual hardware tests
Each release SHALL complete `RELEASING.md`: the automated gates, the hardware test matrix on Linux and Windows, the quick-start test with a new user and the printed-target accuracy check, with the results recorded in the release.

Priority: M (Must) · Milestone: M9 · Ref: 19 §8 · Origin: project owner request, 2026-11-20

#### Scenario: Checklist before publish
- **WHEN** the maintainer publishes a draft release
- **THEN** the release notes link the completed checklist with the tested cameras, microphones and operating systems

### Requirement: NFR-MAIN-011 Changelog fragments
A pull request that changes code SHALL write its changelog entry in its own file `changelog.d/<name>.md`, and the release SHALL move all fragments into `CHANGELOG.md` (docs/19 §8).

Priority: S (Should) · Milestone: M9 · Ref: 19 §8 · Origin: project owner request, 2026-12-22 (merge conflicts in `CHANGELOG.md` in each pull request of a stack)

#### Scenario: Release with fragments
- **WHEN** `changelog.d/a.md` has `### Fixed` with one entry and `changelog.d/b.md` has `### Added` with one entry, and the maintainer runs `cargo xtask version 1.1.0`
- **THEN** the section `## [1.1.0]` of `CHANGELOG.md` has both entries in their groups, and `changelog.d/` has only `README.md`

#### Scenario: Wrong fragment
- **WHEN** a fragment has the heading `### Changes` or has no entry
- **THEN** `cargo xtask ci` fails and names the fragment

#### Scenario: Left fragment at the release
- **WHEN** the maintainer runs `cargo xtask release-check v1.1.0` and `changelog.d/` has a fragment
- **THEN** the check fails and names the fragment

### Requirement: NFR-MAIN-012 CI installs the browsers with a slow package mirror
CI SHALL install the system packages of a Playwright browser only when the runner image does not have the libraries of that browser. It SHALL keep these packages in a cache, so that a pull request does not depend on the speed of a package mirror.

Priority: S (Should) · Milestone: - · Ref: 19 §2.6

#### Scenario: Chromium and Firefox
- **WHEN** a job installs Chromium or Firefox (`tools/ci/install-browsers.sh`)
- **THEN** it uses no apt package, because the runner image has the libraries (`nfr_main_012_chromium_and_firefox_need_no_package`)

#### Scenario: WebKit on the same runner image
- **WHEN** the cache has the packages of the same runner image and the same Playwright version
- **THEN** the job installs these packages and downloads none (`nfr_main_012_an_equal_runner_image_downloads_no_package`)

#### Scenario: WebKit on a new runner image
- **WHEN** the cache has only the packages of another runner image or another Playwright version
- **THEN** apt downloads only the packages that are not in the cache in the correct version, and `main` saves the new set (`nfr_main_012_a_new_runner_image_uses_the_packages_of_the_older_one`)

#### Scenario: Slow mirror
- **WHEN** a try to install the packages takes more than 8 minutes
- **THEN** the next try keeps the packages that are complete and starts with the next mirror of the runner image, with at most 3 tries (`nfr_main_012_a_failed_try_uses_the_next_mirror`)

#### Scenario: Caches of pull requests
- **WHEN** a job of a pull request ends
- **THEN** it saves no packages (`nfr_main_012_only_main_saves_the_packages`)
