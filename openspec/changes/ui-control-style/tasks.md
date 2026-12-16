# Tasks

## 1. Control style

- [x] 1.1 Write the tests first: the scenarios "Same height and font" and "Style check" of FR-UI-009. Then add the control tokens and one rule set for buttons, inputs and selects, and remove the local size and font rules. Verify: `cargo xtask web` and the full e2e suite pass; screenshots of each view at 1280×800 before and after.
- [x] 1.2 Write the tests first: the scenario "History action row". Then fix the action row of the History session page. Verify: `web/e2e/controlStyle.spec.ts` passes.

## 2. History session page

- [x] 2.1 Write the tests first: the scenario "Totals in one place" of FR-PAR-007. Then remove the summary grid values and the tile row, and add best shot, worst shot, score SD and pace to the info panel (values from the core, A2). Verify: `cargo xtask web` and the History e2e tests pass.
- [ ] 2.2 Write the tests first: the scenario "No clipped tables". Then let each table scroll inside its panel. Verify: the clipped-text check at 1280×800 and 820×1180 passes.

## 3. Close

- [ ] 3.1 Update docs/design 13 §6 and §12, `docs/user/` and the History screenshots, and the CHANGELOG. Archive the change, then delete its archive folder.
