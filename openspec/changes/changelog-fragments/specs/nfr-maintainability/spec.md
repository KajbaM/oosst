## ADDED Requirements

### Requirement: NFR-MAIN-011 Changelog fragments
A pull request that changes code SHALL write its changelog entry in its own file `changelog.d/<name>.md`, and the release SHALL move all fragments into `CHANGELOG.md` (docs/19 §8).

Priority: S (Should) · Milestone: M9 · Ref: 19 §8 · Origin: project owner request, 2026-12-22 (merge conflicts in `CHANGELOG.md` in each pull request of a stack)

#### Scenario: Release with fragments
- **WHEN** `changelog.d/a.md` has `### Fixed` with one entry and `changelog.d/b.md` has `### Added` with one entry, and the maintainer runs `cargo xtask version 1.1.0`
- **THEN** the section `## [1.1.0]` of `CHANGELOG.md` has both entries in their groups, and `changelog.d/` has only `README.md`

#### Scenario: Wrong fragment
- **WHEN** a fragment has the heading `### Changes` or has no entry
- **THEN** `cargo xtask ci` fails and names the fragment

#### Scenario: Left fragment at the release
- **WHEN** the maintainer runs `cargo xtask release-check v1.1.0` and `changelog.d/` has a fragment
- **THEN** the check fails and names the fragment
