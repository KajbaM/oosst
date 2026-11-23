# Nfr Maintainability Specification

## Purpose
Requirements for nfr maintainability. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: NFR-MAIN-001 All domain logic lives in oosst-core (pure, deterministic, no unsafe)
The domain rules SHALL be in `oosst-core`. The core SHALL forbid `unsafe` code, SHALL compile for `wasm32-unknown-unknown`, and SHALL have no I/O dependency. The station and the UI (through `oosst-wasm`) SHALL call the core for domain rules.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `cargo xtask ci` runs
- **THEN** it runs `cargo clippy -p oosst-core --target wasm32-unknown-unknown -- -D warnings`, and it fails for a warning or a build error

#### Scenario: No unsafe code and no I/O in the core
- **WHEN** the core is built
- **THEN** `crates/oosst-core/src/lib.rs` has `#![forbid(unsafe_code)]`, and the normal dependencies of the core are only `libm`, `serde`, `serde_json`, `schemars`, `rand_chacha` and `rand_core` without default features

#### Scenario: Determinism rules are lint errors
- **WHEN** code calls a method of the `disallowed-methods` list in `clippy.toml` (for example `f64::sin`, `f64::powf` or `f64::mul_add`), or uses `std::collections::HashMap` or `HashSet`
- **THEN** clippy refuses it with the `clippy.toml` reason (use `libm`, no FMA, use `BTreeMap` or `BTreeSet`)

### Requirement: NFR-MAIN-002 Line coverage of oosst-core ≥ 85 %
The system SHALL satisfy this requirement: Line coverage of `oosst-core` ≥ 85 %. Every FR covered by a test (`19-testing-and-quality.md` §5).

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-MAIN-003 Defaults defined once (settings schema)
Each setting default SHALL be defined once, in the core settings schema. Other structs and the UI SHALL take the default from the schema (the UI through the generated JSON Schema) and SHALL NOT restate it.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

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
The system SHALL satisfy this requirement: CI on Windows and Linux runs every gate on every pull request.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-MAIN-005 The spec in /docs is updated in the same pull request as the…
The system SHALL satisfy this requirement: The spec in `/docs` is updated in the same pull request as the behaviour change.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-MAIN-006 Recomputation is deterministic
The same inputs and the same core version SHALL give identical derived data on each platform, native and WASM, following the determinism rules in `14` §1, principle 8.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `cargo xtask crosscheck` runs (in `cargo xtask ci` when `wasm-pack` and `node` are installed, and in the nightly workflow)
- **THEN** the corpus (luma, synth, detectors, fusion, tracker, scoring, metrics, stream) gives the same 8 FNV-1a section digests in the wasm32 build and in the native build, and the command fails for a difference

#### Scenario: Recompute twice
- **WHEN** the recompute job runs a second time on an ended session with the same control time
- **THEN** `changed_shots` is empty, the stored shots do not change, and `computed_with` is the core version

### Requirement: NFR-MAIN-007 No commercial product names in the repository
Tracked files SHALL NOT contain the name of a commercial shooting-training or scoring product from the deny list in `xtask` . Features SHALL use neutral, descriptive terms. CI SHALL fail when a deny-listed name appears.

Priority: M (Must) · Milestone: M9 · Ref: AGENTS.md · Origin: project owner request, 2026-11-20

#### Scenario: Clean repository
- **WHEN** CI runs `cargo xtask names` on the repository
- **THEN** it finds no deny-listed name and passes

#### Scenario: A new occurrence
- **WHEN** a pull request adds a deny-listed name to a file
- **THEN** `cargo xtask names` fails and names the file and the line

#### Scenario: Old stored setting
- **WHEN** a client loads stored settings with the old time-colour preset value (`<brand>_classic`)
- **THEN** the station reads it as `classic` and saves `classic` from then on
