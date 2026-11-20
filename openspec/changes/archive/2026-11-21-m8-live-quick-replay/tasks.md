# Tasks

## 1. Specification

- [x] 1.1 Remove FR-LIVE-009 from the umbrella `specs/live-view/spec.md` (delete the empty file) and add the docs/13 §5.1 note. Verify: `openspec validate --all --strict` passes.

## 2. Test

- [x] 2.1 Write the Playwright test `FR-LIVE-009 Space replays the last shot on the live target and pauses it`. Verify: it passes.

## 3. Integration

- [x] 3.1 Run `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
