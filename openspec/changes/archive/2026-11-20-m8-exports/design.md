# Design

## Context

History has the session detail (`GET /api/v1/history/sessions/{id}`: snapshot, shots, target), the metric rows (`…/metrics`) and the traces (`…/traces`). The core has the shot direction (`geometry::direction_deg`) and the version (`oosst_core::VERSION`). The target print tool has an SVG writer in true mm (`web/src/tools/print/svgWriter.ts`) and the target face primitives (`cardPrimitives`).

## Decisions

1. **The core writes the files.** `oosst_core::export` has `shots_csv`, `trace_csv` and `summary`. Each takes plain input structs and returns a `String` or a `serde_json::Value`. It does no I/O (A1). WASM exposes `shots_csv_json`, `trace_csv_json` and `summary_json` with the `{ok,result}` or `{ok,message}` answer of the other exports. Alternative: a station endpoint per format. Rejected: the browser has all the data, and a browser-only mode needs the core in WASM.
2. **CSV format.** RFC 4180: comma separator, CRLF line ends, a header row, a field in double quotes when it has a comma, a quote, CR or LF. Numbers use a full stop and no thousands separator. An absent value is an empty field. Columns of the shots CSV, in this order: `session_id, date, shooter, discipline, phase, series, number, kind, status, t_s, x_mm, y_mm, dist_mm, direction_deg, score_int, score_dec, inner_ten, out_of_window`, then each metric key in the order of the registry. `date` is the start time in UTC (RFC 3339). `phase` is the engine run plus 1. `number` is the display number; a deleted shot has an empty number. `score_dec` is the tenths formatted with one decimal ("10.6"). `dist_mm` and `direction_deg` come from the core geometry (`libm`, A15). Booleans are `true` and `false`.
3. **Trace CSV.** Columns `shot, t_s, rel_s, x_mm, y_mm, flags`. `t_s` is the session time, `rel_s` the time from the shot. `flags` is `break` on the first sample after a gap and empty on other samples. The web asks `…/traces` for the shots and the window −C … +`metrics.followthrough_ms` (the schema default), as the overlays do.
4. **JSON summary.** `{"schema": "oosst.summary.v1", "core_version", "session": {id, title, started_utc, shooter, discipline, preset, target_id, status, elapsed_s}, "series": [{phase, series, shots, total_tenths}], "shots": [...], "metric_keys": [...]}`. Each shot has the CSV fields and a `metrics` object. Scores stay integer tenths (A16).
5. **Images.** PNG: `canvas.toBlob` of the History target canvas, as the user sees it. SVG: the target face of `cardPrimitives` (style "full", scale 1, true nominal mm) plus one circle per valid shot with the projectile diameter. Deleted shots are not drawn.
6. **Menu.** The History session header has an Export select menu with the five formats. The file name is `<session title>-<format>.<ext>`, with each character outside `A–Z a–z 0–9 - _` replaced by `_`. A failed export shows the core message in the existing History error line.

## Risks / Trade-offs

- Large sessions make a large trace CSV in memory. The overlay limit already caps the traces request; the export asks in pages of 100 shots.
- The PNG depends on the canvas size of the screen. The SVG gives the exact geometry.
