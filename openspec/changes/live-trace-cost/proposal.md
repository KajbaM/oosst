## Why

The browser makes the picture of the live trace again for each frame. For this, the core wrote all segments of the trace as JSON text, two times for each frame, and the page read the text and made new objects. The cost increased with the time of the hold: one frame took 15 ms after 15 s, and 105 ms to 185 ms after 200 s. A tablet lost frames. Each frame also rendered the complete page again, with all panels that do not show the trace.

## What Changes

- The core gives the segments of the trace as numbers in one array. It gives the colours, the head and the legend as a small JSON text. The live graphs also get numbers.
- The core reads the target and the display settings only when one of them changes.
- The core calculates the speeds only for the speed colours.
- A trace that is full (20 000 samples) drops its oldest 1000 samples in one step. Before, it moved all samples for each new sample, and the page drew the complete trace again for each frame.
- The live trace is in a store. Only the target, the live values, the live graphs and the sample count render for each frame.
- A `state` message with the same shots keeps the shot list, so the views do not calculate the statistics again.

The pictures do not change.

Measured on the development computer, one live frame in the core and the JSON parser:

| Samples in the trace | Before | After |
|---|---|---|
| 500 | 4.8 ms | 0.6 ms |
| 1500 | 13.3 ms | 1.1 ms |
| 5000 | 42 ms | 3.1 ms |
| 20 000 | 105 ms | 11 ms |

Measured with the simulated shooter in Chromium, for each second of the view (two runs of each build, in turn, on a computer with other load):

| View | Main thread before | Main thread after | Scripts before | Scripts after |
|---|---|---|---|---|
| Live | 458 ms | 356 ms | 272 ms | 153 ms |
| Coach | 508 ms | 332 ms | 296 ms | 139 ms |

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-performance`: NFR-PERF-015 (new), the cost of a frame of a long trace.

## Impact

- `oosst-core`: `trace.rs` and `display.rs`. `oosst-wasm`: `LiveTrace` has `render_styled`, `render_packed`, `state_json`, `set_style_json` and `live_graph` instead of `render_styled_json`, `replay_json` and `live_graph_json`.
- `web`: the live store (`liveView.ts`), the segments (`traceSegments.ts`), the target renderer and the views that show a trace.
- No change of the protocol, the settings or the stored data.
