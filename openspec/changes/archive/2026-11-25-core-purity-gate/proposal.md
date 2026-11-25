# Proposal

## Why

NFR-MAIN-001 says the core forbids `unsafe`, has no I/O dependency and compiles for wasm32. Clippy checks the wasm32 build, but nothing checked the `unsafe` attribute, the dependency list or I/O calls in the core code (`cargo xtask traceability` listed NFR-MAIN-001 without a test).

## What Changes

- `xtask/src/core_purity.rs`: `cargo xtask ci` fails when `crates/oosst-core/src/lib.rs` lacks `#![forbid(unsafe_code)]`, when a normal dependency is outside the allow list, or when non-test core code uses `std::fs`, `std::thread`, `std::process`, `std::env`, `SystemTime`, `Instant::now` or a socket type.
- The NFR-MAIN-001 scenario "No unsafe code and no I/O in the core" names the gate.

## Capabilities

### Modified Capabilities

- `nfr-maintainability`: NFR-MAIN-001.

## Impact

`xtask/src/core_purity.rs`, `xtask/src/main.rs`, `openspec/specs/nfr-maintainability/spec.md`.
