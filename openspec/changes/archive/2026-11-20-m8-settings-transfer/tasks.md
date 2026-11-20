# Tasks

## 1. Specification

- [x] 1.1 Remove FR-SET-011 from the umbrella `specs/settings/spec.md`. Verify: `openspec validate --all --strict` passes.
- [x] 1.2 Add the routes to docs/17, the file format to docs/16 §7 and the section to docs/13 §7. Verify: the docs agree with the delta spec.

## 2. Station

- [x] 2.1 Write the Rust tests first: `fr_set_011_*` for the export content, an invalid file, a valid import, the role limit, the dry run and the duplicate rules. Verify: the tests fail before 2.2.
- [x] 2.2 Add the settings transfer handlers, `AppSettingsStore::replace` and the access rows (design decisions 1 to 7). Verify: the tests of 2.1 pass.

## 3. Web

- [x] 3.1 Write the Vitest test of the summary text and the problem list. Verify: the test fails before 3.2.
- [x] 3.2 Add `SettingsTransfer.tsx` to the Settings page with the i18n strings. Verify: the test of 3.1 and the existing web tests pass.
- [x] 3.3 Write the Playwright test `FR-SET-011 settings file export, refused import and confirmed import`. Verify: it passes.

## 4. Integration

- [x] 4.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
