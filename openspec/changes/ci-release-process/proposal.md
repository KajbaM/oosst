# Proposal

## Why

The project approaches 1.0.0. CI runs the Rust and web gates and the end-to-end tests on Linux, with a non-blocking Windows job (Q-PLAT-2). There is no release workflow, no version policy, no changelog, no nightly long tests, and no repository rules for public contributors. A release must be repeatable and verifiable by anyone.

## What Changes

- **CI** (`.github/workflows/ci.yml`): required checks on every pull request: Rust gates, web gates, end-to-end tests (Linux), the names check (`neutral-terminology`), the docs link check (`user-documentation`). The Windows job becomes required when `windows-support` is done. Playwright runs Chromium and, on Windows, Edge (NFR-PORT-002).
- **Nightly** (`nightly.yml`, scheduled): the 2 h soak at 250 fps with 2 clients (NFR-REL-002, simulator), the full golden dataset set, coverage, and the WASM/native cross-check; results as workflow artifacts.
- **Release** (`release.yml`, on a tag `vX.Y.Z` or `vX.Y.Z-rc.N`): check that the tag equals the workspace version, run the full gates, build the artifacts of `distribution-packaging` on each platform, create a draft GitHub Release with the changelog section, checksums, SBOM and licence notices. A person publishes the draft after the manual checklist.
- **Versioning**: SemVer, one version for all crates and the web package; `cargo xtask version X.Y.Z` sets it everywhere; `CHANGELOG.md` (Keep a Changelog), each pull request adds a line under "Unreleased"; the core version stamps recomputed data (A9).
- **Release checklist** (`docs/19` §8 becomes `RELEASING.md`): the automated gates, the manual hardware test matrix (camera models, microphones, Linux and Windows), the quick-start test with a new user, the accuracy check with a printed target, and the sign-off.
- **Repository rules**: branch protection on `main` (required checks, linear history), a pull request template (requirement ids, tests, docs, changelog), issue templates (bug report with the diagnostics bundle, feature request), Dependabot for GitHub Actions, Cargo and npm, `CODEOWNERS`.
- **1.0.0 definition**: M9 acceptance in docs/20 plus the release checklist, on Linux and Windows.

Requirement ids: NFR-MAIN-008, NFR-MAIN-009, NFR-MAIN-010 (new); NFR-MAIN-004 is met when the Windows job is required.

Out of scope:
- Hosting a documentation website.
- macOS CI (Q-PLAT-1).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-maintainability`: NFR-MAIN-008, NFR-MAIN-009, NFR-MAIN-010 (ADDED).

## Impact

- `.github/workflows/` (ci, nightly, release), `.github/` templates, `CODEOWNERS`, `dependabot.yml`.
- `xtask`: `version`, `release-check` (tag versus version, changelog section present).
- `CHANGELOG.md`, `RELEASING.md`; docs/19 §8 points to `RELEASING.md`.
