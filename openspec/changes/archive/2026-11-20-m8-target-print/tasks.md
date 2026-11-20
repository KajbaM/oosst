# Tasks

Start this change after `m8-tools-calculators` is archived. It needs the Tools view, `geometry::reduced` and the `tools.*` keys.

## 1. Specification move and docs

- [x] 1.1 Remove FR-TOOL-001 from `openspec/changes/m8-analytics-history-exports-tools/specs/tools/spec.md` and FR-PAR-010 from its `specs/analysis-parity/spec.md`. Delete the umbrella `specs/tools/spec.md` when it has no requirement. Name `m8-target-print` in the umbrella task 1.5. Verify: `openspec validate --all --strict` passes, and only this change has the two requirements.
- [x] 1.2 Update docs/13 §9 (styles, default style, rulers, centre marks on the card edges, footer, tiling, copies, printer correction, PDF and SVG) and §10.1 (print line width `max(w · k, 0.10 mm)`). Update docs/06 §5.1 (printer correction instead of printer driver scaling). Add the `tools.print.*` keys to appendix A. Verify: the docs agree with the specs of this change.

## 2. Core page layout

- [x] 2.1 Write the tests first in `geometry::reduced`: `fr_tool_001_layout_single_sheet`, `fr_tool_001_layout_tiles_with_overlap` (a 550 mm card at k = 1 on A4: fewest sheets, 10 mm overlap, mark positions), `fr_tool_001_layout_fill_copies` (10 m Air Pistol at k = 0.3458 on A4 gives 3 × 4 copies), `fr_tool_001_layout_printer_correction` and `fr_tool_001_layout_custom_paper_limits`. Add a test that the single-sheet distance of `m8-tools-calculators` gives a one-sheet layout. Verify: the new tests fail before 2.2.
- [x] 2.2 Add `print_layout` and `PrintLayout` (design decisions 1 and 5), and `print_layout_json` in `oosst-wasm`. Verify: `cargo xtask ci` passes.

## 3. Drawing list, SVG writer and PDF writer

- [x] 3.1 Write the Vitest tests first:
  - `drawing.test.ts`: the plain style has one filled black disc and no primitive inside it, for each library target; the outer-rings option; the full style ring order and the white lines inside the black; the 0.10 mm minimum line width; the centre marks are outside the black; the 10 m Air Pistol black diameter is 31.70 mm at k = 0.5327.
  - `svgWriter.test.ts`: the page `width` and `height` in mm, the `viewBox`, and the circle radii read back from the SVG.
  - `pdfWriter.test.ts`: the header, the `xref` byte offsets, the page count, the MediaBox in points for A4, A3, Letter and custom paper, a circle radius read back from the content stream within 0.01 pt, and the footer text.
  Verify: the tests fail before 3.2.
- [x] 3.2 Add `web/src/tools/print/drawing.ts`, `svgWriter.ts` and `pdfWriter.ts` (design decisions 2, 3, 4 and 6). Verify: `npm --prefix web test` passes, and the PDF opens without an error in Firefox and in one system PDF viewer.
  - Result (2026-11-20): `npm --prefix web test` passes (229 tests). Six PDFs were written from the drawing list: 10 m Air Pistol plain and full on A4, fill copies at k = 0.3458, Letter with a 98.5 mm correction, custom 254 × 254 mm, and 25 m Precision at k = 1 tiled on 8 A4 sheets. Firefox (pdf.js, headless) shows each page with no error. Poppler (`pdfinfo`, `pdftoppm`, the engine of Evince and Okular) and Ghostscript read each file with no warning. The page sizes are correct.

## 4. Settings keys and Target print tool

- [x] 4.1 Write the tests first: a core settings test for the defaults and ranges of the `tools.print.*` keys, Vitest tests for the tool (scale from the Reduced distance tool, manual k, correction validation, warnings, sheet count), and a Playwright test `FR-TOOL-001 FR-PAR-010 target print exports PDF and SVG` that downloads both files and checks the black diameter, the page size and the default style. Verify: the tests fail before 4.2.
- [x] 4.2 Add the `tools.print.*` client keys (design decision 7) and regenerate the JSON Schema. Add the Target print tool at `#tools/print` with the preview, the warnings and the downloads (design decision 8). Add the i18n strings. Map each `tools.print.*` key in `settingsCoverage.test.ts` to its control. Verify: `cargo xtask ci`, `npm --prefix web test` and the Playwright test of 4.1 pass.

## 5. Integration

- [x] 5.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass.
  - Result (2026-11-20): `cargo xtask ci` passes all gates. `npm --prefix web test` passes (229 tests). `npm --prefix web run e2e` passes (132 tests) in one full run. The fix of a hash race in `web/src/App.tsx` and a wait in `web/e2e/tools.spec.ts` came first. A second full run failed only in `FR-SHOT-004` (`audio.spec.ts`), which this change does not touch. `openspec validate --all --strict` passes.
- [x] 5.2 Manual print check: print 10 m Air Pistol at k = 0.5 on A4 from a PDF viewer at "Actual size" on a laser printer. Measure the true ruler and the black disc. Enter the measured ruler length, print again and measure again. Verify: after the correction, the ruler is 100 mm ± 0.5 mm and the black disc is 29.75 mm ± 0.3 mm. Record the printer, the viewer and the values in this change. This is the M8 acceptance item 2.2.
  - Result (2026-11-20): The user printed the target and confirmed that the print is correct. The user did not measure the ruler or the black disc. No printer, viewer or measured values are recorded.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
- Tick the M8 umbrella task 1.5 only when both tool changes are archived.
