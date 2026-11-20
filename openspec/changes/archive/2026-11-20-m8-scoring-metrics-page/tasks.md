# Tasks

## 1. Specification

- [x] 1.1 Replace the placeholder scenario of FR-SET-006 in the umbrella delta spec with concrete scenarios (the Scoring and metrics part, and the open Trace and display part). Verify: `openspec validate --all --strict` passes.
- [x] 1.2 Add the note to docs/13 §7.4. Verify: the docs agree with the design.

## 2. Web

- [x] 2.1 Write the Vitest test first: the store fallback and publish, and the coverage test without the exemptions. Verify: the tests fail before 2.2.
- [x] 2.2 Add the form groups, `appSettings.ts`, the publish in `SettingsForm`, the History reads and the i18n strings (design decisions 1 to 4). Verify: the tests of 2.1 and the existing web tests pass.
- [x] 2.3 Write the Playwright test `FR-SET-006 metrics and analysis settings forms change the History charts`. Verify: it passes.

## 3. Integration

- [x] 3.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
