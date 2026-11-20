## Context

See `proposal.md` for the reason.

Current state:
- `m8-tools-calculators` adds the Tools view, the hash routes, `geometry::reduced` with k, the paper sizes, the 6 mm margin and the 30 mm bottom band, and the `tools.*` keys. This change needs it.
- `web/src/targetRenderer.ts` draws on a canvas in logical units. It has no millimetre output. docs/15 says that the renderers must also feed the PDF and print pipeline with SVG output.
- The target definitions (`oosst-spec/data/targets/*.json`) have the rings, `ring_line_width_mm`, `black`, `white_center_dot`, `white_aiming_lines` and `card`. They have no `labels`. The web `Target` type (`web/src/types.ts`) has only a part of these fields.
- The web app has no PDF dependency. The docs/13 §8 session report also needs PDF later.
- The product makes no outbound network call (A14). Fonts cannot come from a CDN.

## Goals / Non-Goals

**Goals:**
- The PDF and the SVG have the same geometry from one drawing list.
- A test can read back each size in the PDF and the SVG and compare it with the target definition.
- No new runtime dependency.

**Non-Goals:**
- A general SVG-to-PDF converter.
- Embedded fonts. The PDF uses the standard font Helvetica.
- The PDF session report.

## Decisions

1. **The page layout is a core function.** `geometry::reduced::print_layout(input) -> PrintLayout` takes the card size in mm, k, the printer correction, the paper, and the copies option. It returns the orientation, the sheets, the card position on each sheet (or each copy), the tile rectangles with the 10 mm overlap, and the positions of the alignment marks, the rulers and the footer. It uses the margin and the band of `m8-tools-calculators`, and a gap of 4 mm between copies. The orientation is the one with fewer sheets; portrait wins a tie. The ruler band is on every sheet; the rulers are on the first sheet only. `oosst-wasm` exports `print_layout_json`. Alternative: layout in TypeScript. Rejected: the sheet fit of the calculator must agree with the layout (A2).
2. **One drawing list, two writers.** `web/src/tools/print/drawing.ts` turns the target definition, the style, k and the correction into a list of primitives in mm: filled circle, stroked circle, line, rectangle and text, with a colour of black, white or grey. `svgWriter.ts` writes the list as SVG with `width` and `height` in `mm` and a `viewBox` in mm. `pdfWriter.ts` writes the list as PDF 1.4. The canvas renderer of the live view does not change. Alternative: draw SVG, then convert it to PDF. Rejected: it needs an SVG parser or a library.
3. **The PDF writer is small and has no dependency.** It writes one page object per sheet, one content stream per page with `q`/`cm` for the mm-to-point transform (72 / 25.4), circles as four Bézier curves, and text with the standard font `/Helvetica` and WinAnsi encoding. It writes a correct `xref` table and trailer. It does not compress the streams. Size limit: about 200 lines. Alternative: jsPDF or pdf-lib. Rejected: a new dependency of several hundred kB for a few primitives, and a licence review (ADR-008). The session report can use the same writer or choose a library in its own change.
4. **Circles are drawn as filled discs, from the outside to the inside.** The full style draws the card in white, then each ring area from the largest diameter down, then the ring lines. A ring line is a stroke centred on the ring diameter, with a width of `max(ring_line_width_mm · k, 0.10 mm)`. Inside the black area the ring lines are white. The plain style draws the black disc as one filled circle and draws nothing inside it. The option "ring lines outside the black" draws only the rings with a diameter larger than the black diameter. docs/13 §10.1 gets the print line width rule.
5. **The printer correction scales everything on the page except the page itself.** factor = `100 / tools.print.ruler_measured_mm`. The core layout multiplies the card size and the ruler lengths by the factor, so the fit and the tiles use the real printed size. The footer shows the factor as a percentage.
6. **The tool reads the full target definition.** The station already serves the target library JSON. `drawing.ts` reads the extra fields (`ring_line_width_mm`, `white_center_dot`, `white_aiming_lines`) with a narrow type in the print module. The shared `Target` type does not change.
7. **New client settings keys (A3, appendix A):**
   - `tools.print.style`: `plain_black` or `full`, default `plain_black`.
   - `tools.print.outer_rings`: bool, default true.
   - `tools.print.paper`: `a4`, `a3`, `letter` or `custom`, default `a4`.
   - `tools.print.custom_width_mm`: 100–1000, default 210. `tools.print.custom_height_mm`: 100–1500, default 297.
   - `tools.print.copies`: `one` or `fill`, default `one`.
   - `tools.print.ruler_measured_mm`: 90.0–110.0, default 100.0.
   - `tools.print.scale_source`: `distance` or `manual`, default `distance`. `tools.print.manual_k`: 0.02–1.0, default 0.5.
8. **Export is a download.** The tool makes a `Blob` and downloads `oosst-target-<target id>-k<k with 4 decimals>.pdf` or `.svg`. The target comes from `GET /api/v1/targets/{id}`, which every role can read. A preview shows the first sheet as inline SVG, scaled to the screen, with the sheet count.
9. **No new ADR.** Decision 3 avoids a dependency, so ADR-008 does not change.

## Risks / Trade-offs

- [PDF viewers scale to the page by default] → The warning is on the tool and in the footer. The true ruler lets the user check each print. The printer correction fixes a constant error.
- [A hand-written PDF can be wrong for some viewers] → A unit test parses the structure (header, `xref` offsets, page count, MediaBox). The manual acceptance prints from two viewers (Firefox and a system PDF viewer) and measures the ruler.
- [Inkjet black is transparent in near-infrared] → The warning tells the user to use laser toner. The tool cannot check it.
- [The change can pass 800 changed lines] → Groups 2 and 3 are independent of the UI. If the code passes 800 lines, the PDF writer and its tests move to a change `m8-pdf-writer` before the tool.

## Migration Plan

New client keys only. An old client has no `tools.print.*` value and uses the defaults. No data migration.
