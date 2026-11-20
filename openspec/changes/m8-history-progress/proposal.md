# Proposal

## Why

History lists sessions with discipline, mode and date filters, but not by shooter, and it has no progress view: no score trend across sessions, no personal bests and no training volume (docs/11 §6, docs/04 FR-HIST-001…004). This change is a slice of `m8-analytics-history-exports-tools` (see its `audit.md`).

## What Changes

- Station: `GET /api/v1/history/progress` returns one entry per saved session: date, shooter, discipline, preset, fire mode, shots, totals, average, series totals, mean radius, and the mean of each stored shot metric (from `shot_metric`).
- Station: the session list (`GET /api/v1/history/sessions`) gets `shooter_id` and `fire_mode`.
- Core: progress grouping (per session, ISO week or month), personal bests per discipline and preset (best total, best series, best average per 10 shots) and the training volume (shots per day, dry and live share). WASM exports.
- Web: a shooter filter in the History scope group (FR-HIST-001), and a "Progress" panel in the History library with the progress chart (score average or any metric, grouping select), the personal bests table and the training-volume calendar.
- Move FR-HIST-001…004 out of the umbrella delta spec `history`.

Requirement ids: FR-HIST-001, FR-HIST-002, FR-HIST-003, FR-HIST-004.

Out of scope:
- The two-session comparison (FR-HIST-005, `m8-session-compare`).
- A cached `session.summary_json` table. The progress route computes the entries on each request from the stored rows.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `history`: FR-HIST-001, FR-HIST-002, FR-HIST-003, FR-HIST-004 (ADDED).

## Impact

- `crates/oosst-station/src/history/`: the progress query and route (read access), the list fields.
- `crates/oosst-core`: a `progress` module; `crates/oosst-wasm`: `progress_json`, `personal_bests_json`, `training_volume_json`.
- `web/src/`: the shooter filter, `ProgressPanel.tsx` and a data module, i18n, Vitest and Playwright tests.
- `oosst-spec/docs/11` §6, `docs/13` §6, `docs/17`.
