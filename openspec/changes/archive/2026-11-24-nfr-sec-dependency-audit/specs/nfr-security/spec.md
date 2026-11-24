## MODIFIED Requirements

### Requirement: NFR-SEC-005 Dependency vulnerability and licence audit in CI
CI SHALL fail when a Rust crate has a known vulnerability, is yanked, or has a licence outside the `deny.toml` allow list (`cargo deny check`). CI SHALL fail when a production web package has a known vulnerability (`npm audit --omit=dev`) or a licence outside the same allow list.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the CI workflow runs on Linux (`.github/workflows/ci.yml`)
- **THEN** it runs `cargo xtask ci` (with `cargo deny check`), `cargo xtask web` (with the web licence check) and `npm audit --omit=dev --prefix web`, and a failure of one of them fails the job

#### Scenario: Web licence check
- **WHEN** the allow list of `deny.toml` has MIT, Apache-2.0 and "Apache-2.0 WITH LLVM-exception" (`xtask/src/third_party.rs`)
- **THEN** "MIT", "(MIT OR GPL-3.0)", "MIT AND Apache-2.0" and "Apache-2.0 WITH LLVM-exception" are allowed, and "GPL-3.0", "MIT AND GPL-3.0" and a package without a licence are refused
