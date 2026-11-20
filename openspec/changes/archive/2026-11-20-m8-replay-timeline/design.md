# Design

## Context

See `proposal.md` for the reason.

Current state:

- `web/src/AnalysisGraphs.tsx` draws each graph as its own uPlot instance (`Chart`). Drag zooms one chart. The per-shot graphs (`distance`, `speed`, `xy`, `score`) come from the core `timeline` points of the shot detail. The session graphs (`score_time`, `intervals`, `shift`) use other x axes.
- `TargetView` holds the replay playhead in its own state. History can set it (`externalPlayhead`), but TargetView does not report it.
- The shot detail (`GET /api/v1/history/sessions/{id}/shots/{number}`) has `points`, `timeline`, `shift` and `metrics`. The station stores the audio envelope as an `audio.env.v1` stream (`AudioEnvRecord.level`, linear full scale × 65535) and the sound decisions as `sound_event` rows.
- uPlot 1.6 has `cursor.sync` (a shared cursor key) and `setScale` hooks.

## Goals / Non-Goals

**Goals:**

- One lane component that knows nothing about the stream it plots (docs/18 X6).
- The window metrics come from the core (A2).

**Non-Goals:**

- A new chart library.
- Lanes in the live view and the Coach drawer.

## Decisions

1. **`TimelineLanes` owns the shared x range.** `web/src/TimelineLanes.tsx` takes `lanes: Lane[]`, the shot time, the playhead, the brush and callbacks. A `Lane` has `id`, `label`, `unit`, `series` (label, colour token, `[t_us, value | null][]`), optional `references` (value and label) and optional `markers` (t_us and label). The component keeps one x range in React state. Each uPlot instance gets that range as its x scale. A `setScale` hook on any lane writes the new range to the state, so all lanes follow. All lanes share one `cursor.sync` key. Alternative: one uPlot with several y axes. Rejected: the lanes have different units and heights, and the audio lane has its own sample times.

2. **Interactions.** Ctrl or Shift with the mouse wheel zooms around the cursor. Buttons zoom in, zoom out, pan left, pan right and reset, for keyboard and touch use (A11). A drag on a lane selects a brush window (uPlot `select` without `setScale`). A click without a drag seeks the replay, as the current charts do. "Clear selection" removes the brush.

3. **Lane data is a pure module.** `web/src/laneData.ts` builds the four History lanes from the shot detail and the target: distance (`timeline.distance_mm`, the ring reference lines of the core `ring_reference_json`, as in the live distance graph (FR-COACH-004), a marker at the shot), X/Y, speed (`speed_smooth_mm_s`, `speed_mm_s`) and audio (`audio.envelope`, with a marker per event). Vitest tests the module without a canvas. The aim-score graph stays in `AnalysisGraphs` as before, as a lane.

4. **Playhead.** `TargetView` gets `onPlayheadChange(t_us | null)`. History passes the value to the lanes. Each lane draws a vertical line at the playhead in a `draw` hook.

5. **Window metrics in the core.** `metrics::window_metrics(points, target, from_us, to_us, smoothing_ms) -> WindowMetrics { covered_ms, mean_distance_mm, p10_pct, speed_mm_s, length_mm }`. It uses the shared window sums of docs/11 §1 (`window.rs`) with the centre (0, 0), and the AAP weights for the mean distance. `oosst-wasm` exports `window_metrics_json(points_json, target_json, from_us, to_us)`, which uses the schema default of `metrics.speed_smoothing_ms` (A3).

6. **Brush highlight on the target.** `TargetView` gets `brush: { from_us, to_us } | null`. After the trace layer, it draws the trace segments whose start time is in the window, with a wider white stroke under the trace colours. The face and trace layers do not change.

7. **Audio in the shot detail.** The station reads the `audio.env.v1` chunks that overlap [episode start, shot + post-shot window]. It keeps the maximum level per 10 ms and converts it to dBFS: 20 · log10(level / 65535), with a floor of −120 dBFS (the web meters use the same floor). `events` are the sound events in the window: `t_onset_us` (or `t_us`), `decision` and `reason`. Without an audio stream, `audio` is `null`.

8. **No new ADR.**

## Risks / Trade-offs

- [Many uPlot instances redraw on each playhead step] → The playhead line uses `plot.redraw(false)` (no data rebuild). History has at most five lanes.
- [The wheel captures page scroll] → The wheel zooms only when the Ctrl key or the Shift key is held. A plain wheel scrolls the page. The lane help text says this.
- [The change can pass 800 changed lines] → The audio part (decision 7 and the audio lane) is separable. If the code passes 800 lines, it moves to its own change.

## Migration Plan

None. The shot detail gets a new field. Older clients ignore it.
