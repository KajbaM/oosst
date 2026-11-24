# Proposal

## Why

NFR-MAIN-002 asks for 85 % line coverage of `oosst-core` and a test for every requirement (docs/19 §5). CI checks the coverage (`cargo xtask coverage`), but no report lists the requirements without a test (`spec-scenarios-batch-5` finding).

## What Changes

- `cargo xtask traceability [--list]` lists the requirement ids of `openspec/specs/` that no test and no manual check of `RELEASING.md` covers (`xtask/src/traceability.rs`). A Rust file covers an id with its snake-case form (`fr_sco_003`, the test-name rule of AGENTS.md). A web test or a Rust test file covers it with the id as written (`FR-SCO-003`).
- `cargo xtask ci` fails when the uncovered **Must** ids are more than `LIMIT` in `xtask/src/traceability.rs` (42 on 2026-11-24). Lower it when a change adds a test for one.
- Concrete scenarios replace the placeholder of NFR-MAIN-002. `LIMIT` in `xtask/src/placeholders.rs` goes down by 1.
- `docs/dev/README.md` lists the new task.

## Capabilities

### Modified Capabilities

- `nfr-maintainability`: NFR-MAIN-002.

## Impact

`xtask/src/traceability.rs`, `xtask/src/main.rs`, `docs/dev/README.md`, `openspec/specs/nfr-maintainability/spec.md`.
- `cargo xtask coverage` on 2026-11-24: 96.16 % line coverage of `oosst-core`.
