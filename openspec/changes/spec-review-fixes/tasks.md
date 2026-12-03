# Tasks

## 1. Specification

- [x] 1.1 Write the delta specs (overlaps, backup count, three titles, "disc", "shot table"). Verify: `openspec validate spec-review-fixes --strict`.

## 2. UI strings and tests

- [ ] 2.1 Use "disc" for the shape in `web/src/i18n.ts` and in the station message "Detected black disc …"; use "Shot table" for the accessible name of the shot table and for the History hint. Update the tests that read these strings. Verify: `cargo test -p oosst-station --bin oosst-station platform`, `npm --prefix web test`, and the e2e files `wizard`, `coach` and `history`.

## 3. Status notes

- [x] 3.1 Update `openspec/GAPS.md` (batch 10: NFR-INST-003) and remove item 4 of the owner list. Verify: `cargo xtask links` and `openspec validate --all --strict` pass.

## Task notes

- 4 scenario titles keep "disk" (FR-DET-002 "Partial disk", FR-DET-003 "Edges, partial disks and peaks", FR-DET-006 "D1 picks the disk over a distractor", FR-DET-009 "Impostor disk never appears in the output"). A delta cannot rename a scenario: `openspec validate` reads a renamed scenario as a lost scenario (`spec-text-cleanup` design D4).
