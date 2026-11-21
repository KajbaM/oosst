# Tasks

## 1. Specification

- [x] 1.1 Move FR-PAR-015, FR-DATA-004 and FR-REP-007 from the umbrella with concrete scenarios; add the docs/13 §8 note. Verify: `openspec validate --all --strict` passes.

## 2. Web

- [x] 2.1 Write the Vitest test first: `report.test.ts` (section choice, page break, the numbers from the core, the PDF text). Verify: the test fails before 2.2.
- [x] 2.2 Add the report builder, the dialog and the Export menu entry with i18n (design decisions 1 to 6). Verify: the test of 2.1 and the existing web tests pass.
- [x] 2.3 Write the Playwright test `FR-PAR-015 History downloads a PDF report with the selected sections`. Verify: it passes.

## 3. Integration

- [x] 3.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
