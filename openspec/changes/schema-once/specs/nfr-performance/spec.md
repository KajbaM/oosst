## MODIFIED Requirements

### Requirement: NFR-PERF-005 Live-target rendering time
UI live-target rendering SHALL take ≤ 4 ms per frame at 60 Hz on the reference laptop, and SHALL give ≥ 30 fps on a 2019-class tablet. The trace layer SHALL append new points without a redraw of the whole trace in most frames.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the browser test streams 4 s of 100 Hz aim samples in real time to the live view (`web/e2e/ui.spec.ts`)
- **THEN** the canvas has 400 trace points, more than 50 frames are drawn, the p95 draw time is at most 4 ms, and more frames are incremental than full

#### Scenario: Check of the display settings for each frame
- **WHEN** the core checks the display settings 2000 times (`crates/oosst-core/src/display.rs`)
- **THEN** all checks together take less than 2 s in a debug build, because they use one settings schema
