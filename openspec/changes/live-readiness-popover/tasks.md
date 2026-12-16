# Tasks

## 1. Readiness popover

- [x] 1.1 Write the tests first: the scenarios "Indicator shows the worst status", "Checklist in the Live view" and "Next step and settings link" of FR-PRO-003 (`web/src/readiness.test.ts`, `web/e2e/readiness.spec.ts`). Then make the top-bar indicator a button with the worst status, and show the checklist in a popover. Remove the card from the Live view. Verify: `cargo xtask web` and `web/e2e/readiness.spec.ts` pass; keyboard and Escape work (NFR-USA-003).
- [x] 1.2 Write the tests first: the scenarios "One banner line for a failed item" and "No second Open settings". Then add the banner line and merge it with the station banner of the same settings group. Verify: `cargo xtask web` and the banner tests of FR-UI-004 pass.

## 2. Composite

- [ ] 2.1 Write the test first: the scenario "No composite tab in the Live view" of FR-COACH-003. Move the FR-COACH-003 e2e test of `web/e2e/ui.spec.ts` to the Composite panel of the Coach view (Wide preset). Then remove the Composite side tab and its state from `App.tsx`. Verify: `cargo xtask web`, `web/e2e/ui.spec.ts` and `web/e2e/coach.spec.ts` pass.

## 3. Close

- [ ] 3.1 Update docs/design 13 §3 and §5, docs/21 §8, `docs/user/` and the user-guide screenshots of the Live view, and the CHANGELOG. Archive the change, then delete its archive folder.
