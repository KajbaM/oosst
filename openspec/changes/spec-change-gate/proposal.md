# Proposal: spec-change-gate

## Why

NFR-MAIN-005 asks that a pull request with a behaviour change also changes the spec. CI checked only that the spec is valid and agrees with some tables. No check found a pull request that changes product code and no spec (`openspec/GAPS.md`, batch 10).

## What Changes

- The CI job `changelog` fails when a pull request changes product code (`crates/*/src`, `web/src`, `data`) and changes no file in `openspec/specs/`, `openspec/changes/` or `docs/design/`. Test files and generated files do not count.
- The label `no-spec` skips the check, for example for a refactoring.
- The two checks of the job are in the script `tools/ci/check-pr-files.sh`, and `cargo xtask ci` tests the script.

## Capabilities

### Modified Capabilities

- `nfr-maintainability`: NFR-MAIN-005.

## Impact

- `.github/workflows/ci.yml`, `tools/ci/check-pr-files.sh`, `xtask/src/pr_files.rs`, `AGENTS.md`.
- The name of the required check `changelog` does not change.
- None of the last 60 merged pull requests fails the new check.
