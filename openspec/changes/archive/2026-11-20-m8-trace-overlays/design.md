# Design

## Context

See `proposal.md` for the reason.

Current state:

- History loads one shot with `GET /api/v1/history/sessions/{id}/shots/{number}` (`recordedShot.ts`) and draws it with the WASM trace model and `TargetView`.
- `history::read_points(connection, id, shot)` reads the samples of a shot's episode through its follow-through.
- `ShotTable` has an optional `selected` row and `onSelect`. It has no tick column.
- `cvd_palette_json` (WASM) gives the colour-blind-safe palette (FR-UI-006 work, `TraceColorEditor.tsx`).
- Shots have `series_index`, `run` and a phase through the session summary.

## Goals / Non-Goals

**Goals:**

- One request for all overlay traces.
- The overlay reuses the target view and its geometry.

**Non-Goals:**

- The colour modes of the single trace (speed, time) for overlays. Each overlay trace has one colour.

## Decisions

1. **One traces route.** `GET /api/v1/history/sessions/{id}/traces?shots=<numbers>&before_ms=<n>&after_ms=<n>` reads each shot with `read_points` and keeps the points in [t − before, t + after]. `before_ms` and `after_ms` are 0–10 000 (default 1000 and 500). At most 200 shots. The route has the role access of the shot detail (read). Alternative: one shot detail request per shot. Rejected: up to 60 requests for a qualification and the full metric work for each.

2. **Overlay data is a pure module.** `web/src/traceOverlay.ts` turns the route answer and the position mode into `{ number, color, points, shot }` per trace: "At shot point" subtracts the shot point from each point, "Absolute" keeps the points. Colours repeat the palette in shot order. Scope rules are here too: the shot numbers of a scope from the snapshot (valid shots only; series key = run and series index; phase = the phase index of the shot).

3. **`TargetView` draws overlays.** A new prop `overlays: OverlayTrace[] | null`. When it is set, the trace layer draws each overlay polyline in its colour (a break starts a new line) and a small dot at its shot point, in place of the single trace. The face, the zoom and the pan do not change. The canvas gets `data-overlay-traces` for tests.

4. **Controls in History.** A segmented control above the target: Single trace, Compare, All traces. Compare shows a tick column in `ShotTable` (new optional props `ticked` and `onTick`), with a limit of 10. All traces shows a scope select (Series, Phase, Session). A position toggle (At shot point, Absolute) and a legend show in both modes. The mode, the position and the scope are view settings (`history.overlay_mode`, `history.overlay_position`, `history.overlay_scope`, FR-UI-002); the ticked shots are not stored.

5. **Window.** before = the History control time (`analysis.preferences.control_ms`); after = the schema default of `metrics.followthrough_ms` (A3).

6. **No new ADR.**

## Risks / Trade-offs

- [60 traces hide each other] → The legend and the position toggle help. Compare limits the set to 10.
- [The change can pass 800 lines] → The scope selection (All traces) is separable from Compare.

## Migration Plan

None.
