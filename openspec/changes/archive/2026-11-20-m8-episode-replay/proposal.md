# Proposal

## Why

The station stores non-shot episodes ("aimed, not fired") and their hold metrics (`m8-metric-engine`, FR-MET-008), but History has no list of them and cannot replay them. docs/13 §6.1 requires their own list and the same replay as a shot. This change is a slice of `m8-analytics-history-exports-tools` (see its `audit.md`).

## What Changes

- Add an "Episodes" panel to History: each stored non-shot episode with its number, start time, duration and the last-C hold metrics (`hold_mr_mm`, `hold_ratio_pct`, `hold_freq_hz`).
- Add a replay of an episode on the History target with the same transport as a shot replay. The trace has no shot.
- Add `GET /api/v1/history/sessions/{id}/episodes/{number}`: the episode row, its samples and its metrics.
- Add a recorded-episode loader to the core trace model (no shot time) and its WASM export.
- Move FR-REP-005 out of the umbrella delta spec `replay`.

Requirement ids: FR-REP-005 (FR-MET-008 display part).

Out of scope:
- Lanes for an episode. The lanes need a shot time.
- Episodes in the live view and the Coach view.
- The *hold drill* preset (docs/12 §5).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `replay`: FR-REP-005 (ADDED).

## Impact

- `crates/oosst-core/src/trace.rs`: `load_recorded_episode`. `crates/oosst-wasm`: `load_episode_json`.
- `crates/oosst-station`: the episode route, its access row (read) and the history query.
- `web/src/`: an episode panel, an episode loader hook, `HistoryView` wiring, i18n strings, Vitest and Playwright tests.
- `oosst-spec/docs/13` §6.1 and `docs/17`.
