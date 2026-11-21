# Tasks

## 1. Specification

- [x] 1.1 Remove FR-SCO-008 from the umbrella `specs/scoring/spec.md`; update docs/13 §7.4. Verify: `openspec validate --all --strict` passes.

## 2. Web

- [x] 2.1 Write the Vitest test first: `targetForm.test.ts` (form fields, apply, ring add and remove, other fields kept). Verify: the test fails before 2.2.
- [x] 2.2 Add `targetForm.ts`, `TargetEditor.tsx`, the new rows and actions of `TargetLibrary.tsx` and the i18n strings (design decisions 1 to 4). Verify: the test of 2.1 and the existing web tests pass.
- [x] 2.3 Write the Playwright test `FR-SCO-008 copy, edit, validate, export, delete and import a custom target`. Verify: it passes.

## 3. Integration

- [x] 3.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
