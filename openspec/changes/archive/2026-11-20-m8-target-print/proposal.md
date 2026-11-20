## Why

Reduced-distance practice needs a target printed at the exact scale k. The UI cannot print a target, and users must draw or scale one by hand. A wrong printer scale gives a wrong sight picture. Ring lines inside the black area make detection less robust (FR-PAR-010).

## What Changes

- Add the **Target print** tool to the Tools view (`#tools/print`). It uses the discipline, the practice distance and the eye offset of the Reduced distance tool, or a k that the user enters.
- Draw the target from the target definition in millimetres, in two styles:
  - **Full official target**: rings, ring lines and the white parts of the definition.
  - **Plain black disc**: no ring lines, numbers or aiming lines inside the black area. Ring lines outside the black area are an option. This style is the default.
- Put these items on the page: a **100 mm verification ruler** (true size), a **100 nominal-mm ruler** (100 · k mm), centre marks at the card edges, and a footer with the target, the discipline, D, e, k, the printer correction, the date and the OOSST version.
- Support A4, A3, Letter and a custom paper size. The tool turns the page to fit the card.
- **Tile** a card that does not fit one sheet over several sheets, with an overlap, alignment marks and a tile label on each sheet.
- Add **printer correction**: the user enters the measured length of the true ruler, and the tool scales the next print by `100 / measured`.
- Add **copies per sheet**: one copy, or as many copies as fit the sheet.
- Export **PDF** and **SVG**. A small PDF writer in the web app makes the PDF, with no new dependency.
- Show a warning to print at 100 % ("Actual size"), and a warning to use carbon-based black (laser toner) for infrared cameras (docs/06 §5.1).
- Move FR-TOOL-001 and FR-PAR-010 out of `m8-analytics-history-exports-tools`.

Requirement ids: FR-TOOL-001, FR-PAR-010.

Out of scope:
- The PDF session report (docs/13 §8). It can use the PDF writer later.
- Number labels on the rings. The target definitions have no `labels` field.
- A print dialog of the browser. The user prints the PDF from a PDF viewer.
- Custom targets that are not in the target library.

## Capabilities

### New Capabilities

None. `m8-tools-calculators` adds the `tools` capability. Archive it first.

### Modified Capabilities

- `tools`: FR-TOOL-001 (ADDED; moved from `m8-analytics-history-exports-tools`).
- `analysis-parity`: FR-PAR-010 (ADDED; moved from `m8-analytics-history-exports-tools`).

## Impact

- `crates/oosst-core/src/geometry/reduced.rs` (from `m8-tools-calculators`): a pure page layout function for tiles and copies. `oosst-wasm`: its JSON export.
- New `web/src/tools/print/`: the drawing list, the SVG writer, the PDF writer and the Target print tool. i18n strings and tests.
- `crates/oosst-core/src/settings`: new `tools.print.*` client keys. Appendix A.
- `oosst-spec/docs/13` §9 and §10.1 (print line width), docs/06 §5.1.
- `openspec/changes/m8-analytics-history-exports-tools`: its specs lose FR-TOOL-001 and FR-PAR-010.
- M8 acceptance 2.2 (print verified at 100 % with a ruler) needs this change and a manual print.
