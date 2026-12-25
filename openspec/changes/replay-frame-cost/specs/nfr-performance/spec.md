## MODIFIED Requirements

### Requirement: NFR-PERF-015 Cost of a frame of a long trace
The UI SHALL read the segments of a trace from the core as numbers, without a text and without an object for each segment. A frame of the live trace or of a replay SHALL render only the parts of the page that show the trace. A full trace SHALL NOT cause a new drawing of the complete trace for each new sample.

Priority: S (Should) · Milestone: - · Origin: `live-trace-cost`

#### Scenario: Segments as numbers
- **WHEN** the web reads a trace with gaps from the core (`web/src/traceSegments.test.ts`, `crates/oosst-wasm/src/packed.rs`)
- **THEN** the numbers of each segment equal the times, the positions, the colours and the interpolation mark of the core render

#### Scenario: New frame of the live trace
- **WHEN** the live trace gets a new frame (`web/src/liveView.test.tsx`)
- **THEN** the parts that show the trace render again, and the page around them does not render

#### Scenario: Full trace
- **WHEN** a trace with the maximum of 20 000 samples gets more samples (`crates/oosst-core/src/trace.rs`)
- **THEN** it drops its oldest 1000 samples in one step, and the next 999 samples drop none

#### Scenario: State message with the same shots
- **WHEN** a `state` message has the shots that the client already has (`web/src/liveShots.test.ts`)
- **THEN** the client keeps the same shot list, and the views do not calculate the statistics again

#### Scenario: Frame of a replay
- **WHEN** a replay in History moves its playhead (`web/src/TimelineLanes.test.tsx`, `web/src/TargetView.test.tsx`)
- **THEN** the line of the playhead moves on every lane, and no lane draws again
- **AND** the page around the target does not render, and the shot markers draw again only when the playhead passes the time of a shot
