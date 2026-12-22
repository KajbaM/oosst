## 1. Fragments

- [x] 1.1 Add the fragment parser, the check and the merge to `xtask/src/release.rs`, with tests `nfr_main_011_…`.
- [x] 1.2 `cargo xtask version` adds and deletes the fragments; `cargo xtask release-check` refuses left fragments; new command `cargo xtask changelog`; `cargo xtask ci` checks the fragments.
- [x] 1.3 The CI job `changelog` accepts a fragment.
- [x] 1.4 Add `changelog.d/README.md`, and update `AGENTS.md`, `RELEASING.md` and the header of `CHANGELOG.md`.
- [x] 1.5 Write the entry of this change as the first fragment.

## 2. Verification

- [x] 2.1 Run `cargo xtask ci` and `openspec validate --all --strict`.
