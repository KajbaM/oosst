# Proposal

## Why

NFR-SEC-005 (dependency vulnerability and licence audit in CI) has the migration placeholder scenario. CI audits the Rust crates (`cargo deny check` in `cargo xtask ci`) and the vulnerabilities of the web packages (`npm audit --omit=dev`), but nothing checks the licences of the web packages.

## What Changes

- `cargo xtask web` checks that each production web package of `web/package-lock.json` has a licence of the `[licenses]` allow list of `deny.toml` (`xtask/src/third_party.rs`). The Rust crates and the web packages use one list.
- Concrete scenarios replace the placeholder of NFR-SEC-005. `LIMIT` in `xtask/src/placeholders.rs` goes down by 1.

## Capabilities

### Modified Capabilities

- `nfr-security`: NFR-SEC-005.

## Impact

`xtask/src/third_party.rs`, `xtask/src/main.rs`, `.github/workflows/ci.yml` (comment), `openspec/specs/nfr-security/spec.md`.
- `web/.prettierignore` skips the generated `web/public/help` (git-ignored), which `npm run build` writes before `cargo xtask web` runs in CI.
