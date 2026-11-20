## ADDED Requirements

### Requirement: NFR-MAIN-008 Tagged releases are built by CI
A tag `vX.Y.Z` (or `vX.Y.Z-rc.N`) SHALL start a release workflow that checks the tag against the workspace version, runs all gates, builds every release artifact on its platform, and creates a draft release with the changelog section, checksums, SBOM and licence notices.

Priority: M (Must) · Milestone: M9 · Ref: 19 §8 · Origin: project owner request, 2026-11-20

#### Scenario: Matching tag
- **WHEN** the maintainer pushes the tag `v1.0.0` on a commit whose workspace version is 1.0.0
- **THEN** the workflow creates a draft release "OOSST 1.0.0" with the artifacts of NFR-INST-007 and the `CHANGELOG.md` section of 1.0.0

#### Scenario: Wrong tag
- **WHEN** the tag is `v1.0.1` and the workspace version is 1.0.0
- **THEN** the workflow fails before the build and names both versions

### Requirement: NFR-MAIN-009 One version and a changelog
All crates and the web package SHALL have the same SemVer version, set by `cargo xtask version`, and `CHANGELOG.md` SHALL have a section for each release.

Priority: M (Must) · Milestone: M9 · Ref: 19 §8 · Origin: project owner request, 2026-11-20

#### Scenario: Version bump
- **WHEN** the maintainer runs `cargo xtask version 1.1.0`
- **THEN** every `Cargo.toml` of the workspace and `web/package.json` have 1.1.0, and `CHANGELOG.md` gets a section 1.1.0 from "Unreleased"

### Requirement: NFR-MAIN-010 Release checklist with manual hardware tests
Each release SHALL complete `RELEASING.md`: the automated gates, the hardware test matrix on Linux and Windows, the quick-start test with a new user and the printed-target accuracy check, with the results recorded in the release.

Priority: M (Must) · Milestone: M9 · Ref: 19 §8 · Origin: project owner request, 2026-11-20

#### Scenario: Checklist before publish
- **WHEN** the maintainer publishes a draft release
- **THEN** the release notes link the completed checklist with the tested cameras, microphones and operating systems
