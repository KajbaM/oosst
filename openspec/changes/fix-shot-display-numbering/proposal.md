## Why

After undo or delete, the UI shows wrong shot numbers. The core renumbers correctly: each shot has a `display_number`, a `series_index` and a `number_in_series`. But several UI parts show the stable record `number` (`id + 1`) or compute series with a fixed size of 10. Example: shots 1, 2 and 3, then undo of shot 3. The next shot shows as "#4" on the last-shot card, but it is shot 3.

## What Changes

- Show the core display label (`display_number`, with `S` for sighters, `—` for deleted shots) everywhere the UI shows a shot number:
  - the last-shot card,
  - "AT SHOT n" in the live panel,
  - the History shot table,
  - shot-number references in session statistics (best and worst shot, first and last shot of a series),
  - the accessible names of the Replay, Delete and Restore buttons.
- Take series membership from the core `series_index` and `number_in_series`, not from the record number and a fixed series size:
  - the series strip and series total on the last-shot card,
  - the series filter of the Composite view.
- Make core session statistics group series by `series_index` when the shots carry it. Keep the fixed-size grouping only for shots without `series_index` (older sessions).
- Keep the stable record `number` as the internal key for React rows, metric rows, replay links and commands. It never changes.

Requirement ids: FR-SES-006, FR-SES-007, FR-LIVE-003.

Out of scope:
- Engine renumbering rules (docs/12 §4). The core already implements them, and its tests pass.
- Series sizes from presets in the History view of sessions recorded before `series_index` existed.
- Kind changes after the fact (FR-SES-011).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `sessions`: FR-SES-006 (display renumbering after undo, delete and restore), FR-SES-007 (series from the session actor in every view).
- `live-view`: FR-LIVE-003 (last-shot card and series strip show display numbers and core series).

## Impact

- `web/src`: `ShotSummary.tsx`, `LivePanel.tsx`, `CompositeView.tsx`, `HistoryView.tsx`, `ShotTable.tsx`, `SessionRuntime.tsx` (`shotLabel`), `SessionStats.tsx` if it shows shot numbers.
- `crates/oosst-core/src/session_stats.rs`: series grouping and reported shot numbers; `crates/oosst-wasm` binding if the input type changes.
- `web/e2e/live.spec.ts`: E2E-04 uses `Delete shot ${first.number}` button names. These names change to the display label.
- No protocol, storage or station change. The station already sends `display_number`, `series_index` and `number_in_series` in `shot.created` and `shot.updated`, and stores them.
