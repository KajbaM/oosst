# Tasks

## 1. Specification

- [x] 1.1 Add the notes to docs/13 and the fixed marker size entry to docs/21. Verify: the docs agree with the design.

## 2. Core

- [x] 2.1 Write the Rust tests first: `fr_set_006_display_*` for the defaults, the stored value read and the heading range. Verify: the tests fail before 2.2.
- [x] 2.2 Add the two fields to `display::DisplaySettings` (design decision 1). Verify: the tests of 2.1 pass.

## 3. Web

- [x] 3.1 Add the marker and the heading to `TargetView` and the two controls with i18n (design decisions 2 to 4); remove the exemptions. Verify: the existing web tests pass.
- [x] 3.2 Write the Playwright test `FR-SET-006 shot marker and trace heading display options`. Verify: it passes.

## 4. Integration

- [x] 4.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
