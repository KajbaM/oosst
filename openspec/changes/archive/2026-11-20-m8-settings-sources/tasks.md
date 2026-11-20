# Tasks

## 1. Specification

- [x] 1.1 Remove FR-SET-012 from the umbrella `specs/settings/spec.md`. Verify: `openspec validate --all --strict` passes.
- [x] 1.2 Add the notes to docs/14 §6, docs/17 §4.2 and docs/13 §7.4. Verify: the docs agree with the delta spec.

## 2. Core and station

- [x] 2.1 Write the Rust tests first: `fr_set_012_*` for the default, app, equipment and reset cases, and the `sources` field of both answers. Verify: the tests fail before 2.2.
- [x] 2.2 Add `Settings::leaf_sources` and the `sources` field (design decisions 1 and 2). Verify: the tests of 2.1 pass.

## 3. Web

- [x] 3.1 Add the source line to `SettingsForm` with the i18n strings (design decision 3). Verify: the existing web tests pass.
- [x] 3.2 Write the Playwright test `FR-SET-012 settings form shows the source layer`. Verify: it passes.

## 4. Integration

- [x] 4.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
