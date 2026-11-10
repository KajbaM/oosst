## Context

Each shot carries two kinds of number (crates/oosst-station/src/session_actor/view.rs):
- `number` is the stable record number (`id + 1`). It never changes. History rows, metric rows, replay links and commands use it as a key.
- `display_number`, `series_index` and `number_in_series` come from the core renumbering (crates/oosst-core/src/session/shots.rs `renumber`). They change after undo, delete, restore and kind changes. The core then emits `shot.updated` for every changed shot, and the web store replaces those shots.

The shot table "No" column already uses `display_number` through `shotLabel` (web/src/SessionRuntime.tsx). Other views show `number`. Several views also compute series as `floor((number − 1) / 10)` with a local `SERIES_SIZE = 10`. That breaks rule A2 (one implementation of session rules) and rule A3 (defaults defined once).

## Goals / Non-Goals

**Goals:**
- One rule in the UI: show the display label, and key by the record number.
- Series membership in every view comes from the session actor.

**Non-Goals:**
- No change to the engine renumbering, the protocol or storage.

## Decisions

1. **Resolve labels in the UI from the shot list.** The core statistics keep returning record numbers (`best_shot`, `first_shot` and so on), because they are keys for links. The UI maps a record number to its shot and shows `shotLabel(shot)`. Alternative: the core returns labels. Rejected, because labels depend on kind and status, which the statistics input does not need, and a key must stay stable.
2. **One helper for the shown number.** Use `shotLabel` (or a variant without zero padding where the layout needs it) in every view and in the accessible names of the row buttons. A deleted row has no display number. Its button names use "deleted shot at <time>" so that they stay unique without a number.
3. **Series from `series_index`.** The series strip, the Composite filter and the current-series total select shots by `series_index` of the newest valid shot. The strip length is the number of valid shots in that series. The dots count comes from the shots, not from a constant. If a later change needs the planned series size for empty dots, take it from the session snapshot, not from a literal.
4. **Core statistics group by `series_index` when present.** `SessionShot` gets an optional `series_index`. `series_stats` groups by it when every shot has it, else it uses `series_size` chunks. Deleted shots are not in the input, because the UI already filters them. Statistics stay deterministic (BTreeMap order).
5. **Remove the local `SERIES_SIZE` constants.** The fallback series size for the statistics call comes from the core default through WASM, not a TypeScript literal.

## Risks / Trade-offs

- [E2E tests find buttons by `Delete shot ${number}`] → Update E2E-04 to use the display label. The test keeps every assertion.
- [Sessions recorded before `series_index` existed] → The fallback grouping keeps the old behaviour for them.
- [A shot changes series after a delete] → The core emits `shot.updated` for it, so the strip updates in the same render.
