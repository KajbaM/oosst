# Design

## Context

See `proposal.md` for the reason.

- `metrics::timeline(points, target, shot_us)` gives per-sample R, X, Y and smoothed speed relative to the shot. `metrics::shift_curve` gives the shift curve of a shot.
- `simulator.rs` has a seeded `ChaCha8Rng` and a Gaussian helper (A15).
- The traces route returns the samples of several shots in a window (`m8-trace-overlays`).
- The statistics scope reaches History through `onScopeShots` (`m8-analysis-charts`).

## Goals / Non-Goals

**Goals:**

- All curves and estimates in the core (A2), deterministic (A15).

## Decisions

1. **Scope curves.** `metrics::scope_curves(traces: &[ScopeTrace], target, from_ms, to_ms, step_ms) -> ScopeCurves`. A `ScopeTrace` is a shot time and its samples. For each shot, the module builds the core timeline and interpolates R, X, Y and the smoothed speed at each grid offset (linear between two samples of one run; no value across a break or a gap). The curve value is the mean over the shots with a value; `n` counts them. Grid: [−2000, +500] ms in 10 ms steps.

2. **Mean shift.** `metrics::mean_shift(traces, target)`: the mean score in tenths of the shot shift curves at each Δ, with n.

3. **Probability.** `metrics::probability(shots: &[(f64, f64)], target, sigma_mm, samples, seed) -> Probability { expected_total, shares: [{score, share_pct}] }`. Each sample adds a Gaussian offset (σ in x and y) to the shot point and scores it with the target (integer score). The expected total is the sum over the shots of the mean score of their samples. σ = 0 scores each shot one time. The generator is `ChaCha8Rng::seed_from_u64(seed)`; the web uses the seed 1. The probability module has its own unclipped Box–Muller helper; the simulator helper clips at ±3σ and stays as it is, so the simulator output does not change.

4. **Web panel.** `web/src/ScopeGraphs.tsx` loads the traces of the scope shots from the traces route (before 2000 ms, after 500 ms) and calls the WASM functions. Tabs: Distance (R, X, Y lines), Coordination (mean R with the last 0.2 s shaded and the `coord_slope` mean and SD from the session statistics), Shift (mean score versus Δ), Speed, Intervals (score bars at the shot times; 10s highlighted), Probability (expected total and the share per score as bars). The settings `analysis.probability.sigma_ammo_mm` and `analysis.probability.samples` use the schema defaults.

5. **No new ADR.**

## Risks / Trade-offs

- [The probability is slow with many shots] → 60 shots × 10 000 samples is 600 000 scorings, about 0.1 s in WASM. The panel computes it only when the Probability tab is open.
- [The change can pass 800 lines] → The probability (decision 3) is separable.

## Migration Plan

None.
