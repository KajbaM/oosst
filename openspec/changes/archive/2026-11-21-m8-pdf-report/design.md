# Design

## Context

The target print tool has a drawing list (`Primitive`: circle, line, rect, text, clip), an SVG writer and a PDF writer with greyscale and Helvetica. The core gives the statistics (`session_statistics_json`), the group geometry (`group_summary_json`), the trend (`metric_trend_json`) and the correlation (`correlation_json`). History has the session detail, the metric rows and the annotations route.

## Decisions

1. **Pages.** A4 portrait (210 × 297 mm), margin 15 mm. A layout helper keeps a cursor and starts a new page when a block does not fit. Each page has a footer with the session title, the page number and the OOSST version.
2. **Target drawings.** The target face uses `cardPrimitives` (style "full") scaled to the block width; shots are grey circles with the projectile diameter, the MPI is a cross, the extreme spread is a line between its two shots.
3. **Tables.** Fixed column widths; text with Helvetica at 8 pt; a long table continues on the next page with its header again.
4. **Graphs.** A plot box with axes and tick labels; the trend is a polyline (line primitives) with the moving average dashed by short segments; the correlation is dots and the regression line, with r and n under the box. Below `analysis.min_n_correlation` shots the box says how many shots are needed, as in History.
5. **Data from the core only** (A2): every number in the report comes from a core call or from the stored session; the report formats it (scores from tenths, A16).
6. **Dialog.** The section choice is a per-client view setting `oosst.v1.view.history.report_sections`.

## Risks / Trade-offs

- Helvetica WinAnsi has no glyph for some names (for example Cyrillic); the writer prints `?`. docs/13 §8 gets a note.
