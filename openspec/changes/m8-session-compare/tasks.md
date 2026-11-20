# Tasks

## 1. Specification move and docs

- [ ] 1.1 Remove FR-HIST-005 from the umbrella `specs/history/spec.md`. Verify: `openspec validate --all --strict` passes.
- [ ] 1.2 Update docs/13 §6 (the Compare panel). Verify: the docs agree with the specs.

## 2. Compare panel

- [ ] 2.1 Write the Vitest test first: `sessionCompare.test.ts` (rows, differences, null sides, metric means). Verify: the test fails before 2.2.
- [ ] 2.2 Add `sessionCompare.ts`, `SessionCompare.tsx`, the lifted model state and the i18n strings (design decisions 1 to 3). Verify: the test of 2.1 and the existing web tests pass.
- [ ] 2.3 Write the Playwright test: `FR-HIST-005 History compares two sessions and uses one as the model`. Verify: it passes.

## 3. Integration

- [ ] 3.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
