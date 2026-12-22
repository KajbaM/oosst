# Proposal: radius-stability-graph

## Why

docs/13 §7.3 asks for a graph of the radius stability in Settings → Detection. A stable radius shows that the detection is correct: a jump or a wide spread shows bad light, a bad focus or a wrong object. The graph was not built (`openspec/GAPS.md`).

## What Changes

- The station keeps the measured disc radius of the last 10 s of each camera pipeline and gives it with `GET /api/v1/devices/cameras/{id}/radius`.
- Settings → Detection shows the radius graph with the median, the spread and the limit of a stable radius (2 %, the limit of the scale lock).
- A browser test with the simulated camera checks the graph, the live results of D1 and D2, and that a changed gate acts on the running pipeline.

## Capabilities

### Modified Capabilities

- `detection`: FR-DET-014, FR-DET-013.

## Impact

- `crates/oosst-station/src/camera/radius_tail.rs`, `crates/oosst-core/src/geometry/calibration.rs` (`radius_spread`), `web/src/RadiusPlot.tsx`, `web/src/radiusRenderer.ts`.
- The vision thread writes one atomic value for each valid sample. It does not wait (A4).
- A new route with the class `read`.
