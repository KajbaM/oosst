## MODIFIED Requirements

### Requirement: NFR-MAIN-001 All domain logic lives in oosst-core (pure, deterministic, no unsafe)
The domain rules SHALL be in `oosst-core`. The core SHALL forbid `unsafe` code, SHALL compile for `wasm32-unknown-unknown`, and SHALL have no I/O dependency. The station and the UI (through `oosst-wasm`) SHALL call the core for domain rules.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `cargo xtask ci` runs
- **THEN** it runs `cargo clippy -p oosst-core --target wasm32-unknown-unknown -- -D warnings`, and it fails for a warning or a build error

#### Scenario: No unsafe code and no I/O in the core
- **WHEN** `cargo xtask ci` runs the core purity gate (`xtask/src/core_purity.rs`)
- **THEN** it fails when `crates/oosst-core/src/lib.rs` lacks `#![forbid(unsafe_code)]`, when a normal dependency is not `libm`, `serde`, `serde_json`, `schemars`, `rand_chacha` or `rand_core`, or when core code outside the tests uses `std::fs`, `std::thread`, `std::process`, `std::env`, `SystemTime`, `Instant::now` or a socket type

#### Scenario: Determinism rules are lint errors
- **WHEN** code calls a method of the `disallowed-methods` list in `clippy.toml` (for example `f64::sin`, `f64::powf` or `f64::mul_add`), or uses `std::collections::HashMap` or `HashSet`
- **THEN** clippy refuses it with the `clippy.toml` reason (use `libm`, no FMA, use `BTreeMap` or `BTreeSet`)
