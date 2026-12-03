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
CI SHALL run every gate (the Rust gates, the web gates and the Playwright suite) on Windows and Linux for every pull request. A failed gate SHALL block the merge.

Priority: M (Must) · Milestone: - · Ref: 19 §1 · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the test reads `.github/workflows/ci.yml` (`xtask/src/release.rs`, `nfr_main_004_ci_runs_every_gate_on_windows_and_linux_for_pull_requests`)
- **THEN** the workflow runs on `pull_request`, its test job has the OS matrix `ubuntu-22.04` and `windows-latest`, and the job runs `cargo xtask ci`, `cargo xtask web` and `npm --prefix web run e2e`

#### Scenario: A Windows failure blocks the merge
- **WHEN** a gate fails on `windows-latest` in a pull request
- **THEN** the pull request cannot merge (not met: the Windows job has `continue-on-error` until `windows-support`, Q-PLAT-2; `ci-release-process` 4.1)

### Requirement: NFR-MAIN-005 The spec in /docs is updated in the same pull request as the…
The spec (`openspec/specs/` and `docs/design/`) SHALL be updated in the same pull request as the behaviour change. CI SHALL fail when the settings schema and appendix A disagree, when the command permissions and `17` §3.7 disagree, when the OpenSpec specs are not valid, when the placeholder scenarios grow, and when an id in `docs/archive/` has no requirement.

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

#### Scenario: Archived ids have a requirement
- **WHEN** `cargo xtask ci` reads the FR and NFR ids of `docs/archive/` (`xtask/src/archive_ids.rs`, `nfr_main_005_archived_id_without_a_requirement_fails`)
- **THEN** it fails for an id without a `### Requirement:` heading in `openspec/specs/` or in the delta spec of an open change, and an archived change does not count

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
