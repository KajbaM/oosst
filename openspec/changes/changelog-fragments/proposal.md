# Proposal

## Why

Each pull request that changes code adds a line at the top of `### Changed` (or `### Added`, `### Fixed`) in `CHANGELOG.md`. When one pull request merges, all other open pull requests have a merge conflict in `CHANGELOG.md`. A stack of seven pull requests then needs a rebase with a manual resolution in each pull request (2026-12-22, stack #228 to #235 after the merge of #222). GitHub does not use a merge driver of `.gitattributes`, so `merge=union` does not solve this on GitHub.

## What Changes

- A pull request writes its changelog entry in its own file `changelog.d/<change>.md` (a changelog fragment), not in `CHANGELOG.md`. Two pull requests then do not change the same file.
- A fragment has the Keep a Changelog groups (`### Added`, `### Changed`, `### Deprecated`, `### Removed`, `### Fixed`, `### Security`) and entries that start with `- `.
- `cargo xtask version <x.y.z>` adds the entries of all fragments to the new release section of `CHANGELOG.md` and deletes the fragments.
- `cargo xtask changelog` checks the fragments and shows the "Unreleased" section with them. `cargo xtask ci` checks the fragments.
- `cargo xtask release-check <tag>` fails when a fragment is left.
- The CI job `changelog` accepts a fragment or a change of `CHANGELOG.md`.
- `AGENTS.md`, `RELEASING.md` and the header of `CHANGELOG.md` describe the fragments.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-maintainability`: new requirement NFR-MAIN-011 "Changelog fragments".

## Impact

- `xtask/src/release.rs`, `xtask/src/main.rs`, `.github/workflows/ci.yml`.
- New folder `changelog.d/` with `README.md`.
- The entries that are in "Unreleased" now stay there. The open stack #228 to #235 can keep its `CHANGELOG.md` lines, or move them to fragments in a later rebase.
