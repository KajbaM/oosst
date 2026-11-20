# Proposal

## Why

History shows per-shot curves only. Classic analysis graphs average the curves over a scope of shots: Distance (R, X, Y), Coordination, Shift, Speed, Intervals and Probability (docs/11 §5, docs/03 FR-PAR-005). Coaches compare these averages between sessions. This change is a slice of `m8-analytics-history-exports-tools` (see its `audit.md`).

## What Changes

- Core: scope-averaged curves aligned at the shot time over [−2000, +500] ms in 10 ms steps: mean R, X, Y and speed, with the number of shots at each step. The mean shift curve over the scope. A Monte-Carlo probability estimate with a seeded generator (A15).
- WASM exports for the curves and the probability.
- Web: a "scope graphs" panel in History with the tabs Distance, Coordination, Shift, Speed, Intervals and Probability, for the shots of the statistics scope. The traces come from the traces route (`m8-trace-overlays`).
- Move FR-PAR-005 out of the umbrella delta spec `analysis-parity`.

Requirement ids: FR-PAR-005.

Out of scope:
- Compare with model (FR-PAR-006) and the shift what-if (FR-PAR-014). They go to `m8-model-compare`.
- The Alt+1…9 shortcuts for the tabs.
- Settings controls for `analysis.probability.*` (FR-SET-006). The panel uses the schema defaults.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `analysis-parity`: FR-PAR-005 (ADDED).

## Impact

- `crates/oosst-core/src/metrics/`: a scope curves module and a probability function. `crates/oosst-wasm`: `scope_curves_json`, `probability_json`.
- `web/src/`: `ScopeGraphs.tsx` and a data module, History wiring, i18n, Vitest and Playwright tests.
- `oosst-spec/docs/11` §5 and `docs/13` §6.3.
