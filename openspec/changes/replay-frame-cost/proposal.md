## Why

A replay in History rendered the complete page for each frame. The only reason was the line of the playhead in the timeline lanes. Each frame also drew each lane again, drew the markers of all shots again, and made the browser paint the complete shot table again.

Measured in headless Chromium with a loop replay (main thread of the page, 1366 × 900, development host):

| Session | Before | After |
|---|---|---|
| 71 shots | 712 to 727 ms/s, 60 frames/s | 191 ms/s, 60 frames/s |
| 1241 shots | 982 ms/s, 19 frames/s | 253 ms/s, 60 frames/s |
| 1241 shots, all markers shown | 803 ms/s, 15 frames/s | 264 ms/s, 60 frames/s |

## What Changes

- The time of the playhead goes only to the lanes. It is not a state of the History view.
- The playhead is an element above each lane. A replay moves this element, and the lane does not draw again.
- The shot markers and the group overlays have a layer of their own on the target. It is drawn again only when the shown shots or the view change.
- The browser keeps the picture of the shot table and of the statistics tables while another part of the page moves.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-performance`: NFR-PERF-015, the cost of a frame of a replay.

## Impact

- `web/`: `HistoryView.tsx`, `AnalysisGraphs.tsx`, `TimelineLanes.tsx`, `TargetView.tsx`, `playhead.ts` and two styles. No change of the station or of the data.
