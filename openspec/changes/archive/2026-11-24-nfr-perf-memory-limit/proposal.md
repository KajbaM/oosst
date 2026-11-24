# Proposal

## Why

NFR-PERF-004 (resident memory ≤ 300 MB in steady state) has the migration placeholder scenario. The soak test measured the growth of the resident memory only (NFR-REL-002).

## What Changes

- `crates/oosst-station/tests/soak.rs` also checks that the resident memory at the start and at the end of the soak is at most 300 MB. The nightly workflow runs the soak for 2 h in release mode.
- A concrete scenario replaces the placeholder. `LIMIT` in `xtask/src/placeholders.rs` goes down by 1.
- The soak uses the simulated camera at 250 fps on the CI machine, not the reference laptop.

## Capabilities

### Modified Capabilities

- `nfr-performance`: NFR-PERF-004.

## Impact

A test and `openspec/specs/nfr-performance/spec.md`. No product code change.
