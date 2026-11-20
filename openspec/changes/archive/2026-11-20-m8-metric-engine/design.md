# Design

## Context

See `proposal.md` for the reason.

Current state:

- `oosst_core::metrics` runs the analyzers of `ANALYZERS` (`core.timing`, `core.hold_zone`, `core.speed`, `core.position`, `core.hold`, `core.follow_through`) on a `ShotContext`. The context computes the shared window sums one time (`window.rs`). `core.hold` has `hold_mr_mm`, `hold_sd_x_mm` and `hold_sd_y_mm`.
- `metrics::shift_curve` already scores p(t_s + Δ) for Δ ∈ [−1000, +100] ms in 10 ms steps.
- `MetricParams` holds the window lengths. The station builds it with `MetricParams::default()` (session actor, history detail, recompute). `metrics.release_quality_weights` is in the settings schema, but nothing reads it.
- `oosst_core::live::live_metrics` runs every analyzer on the live trace. The web client calls it through WASM on live updates.
- `GET /api/v1/sessions/{id}/episodes` returns the stored `episode` rows. The station reads aim samples by time range with `history::aim::read_points`.
- Metric labels and help texts come from the core registry. The UI shows registered metrics generically (FR-MET-009).

## Goals / Non-Goals

**Goals:**

- Every new value has one implementation, in the core (A2), with deterministic arithmetic (A15).
- Each docs/11 §7 vector (MV10 to MV15) is a core unit test.
- Live updates stay fast enough with the new analyzers.

**Non-Goals:**

- Reading the `metrics.*` settings in the station. `m8-metric-params` does this.
- A UI for episode metrics.

## Decisions

1. **Two analyzers.** `core.hold` gets `hold_sd_mm`, `hold_ellipse_area_mm2`, `hold_ellipse_angle_deg`, `hold_ratio_pct`, `hold_freq_hz` and `settling`. Its window becomes W[min(−C, −3000), 0], because `settling` reads W[−3000, 0]. A new `core.release` analyzer computes the §3.2 metrics. Its window is W[−C, +100], because the shift curve reads up to +100 ms. Alternative: one analyzer per metric. Rejected: the metrics share the AAP and the control window sums.

2. **Time weighting as in docs/11 §1.** The hold metrics use the forward-hold sample weights of the control window, the same weights as the AAP and `hold_sd_x_mm`. `hold_ratio_pct` divides by the covered time, as the other percent-in-zone metrics do. The ellipse comes from the eigenvalues of the 2 × 2 time-weighted covariance (closed form, no iteration).

3. **Ellipse angle convention.** `hold_ellipse_angle_deg` is the direction of the major axis, clockwise from 12 o'clock, in [0, 180). A horizontal major axis gives 90. This matches `dir_deg`, and an axis has no sign. docs/11 §3.1 gets this rule.

4. **Sway frequency without an FFT library.** The analyzer resamples the detrended x and y on a uniform grid at the median valid sample period, with linear interpolation. Detrending removes the least-squares line. It evaluates the DFT power (x and y power added) at 1 Hz steps from 1 Hz to 20 Hz, then at 0.1 Hz steps within ±1 Hz of that peak, like a zero-padded FFT peak search. The peak gives `hold_freq_hz`. Each frequency uses one `libm::sincos` and a complex rotation per sample, so the cost is about 41 × n complex multiplications (n ≈ 100 at 100 Hz). A full 0.1 Hz scan (191 frequencies) made `shot_metrics` 3.3 times slower than before this change; the two-step search makes it 1.7 times slower. When C < 1000 ms, the value is the zero-crossing estimate: sign changes of the detrended x and y, f = changes / (2 · covered duration), mean of x and y. The value is `null` with fewer than 10 valid samples. Alternative: a radix-2 FFT. Rejected: it needs a power-of-two grid and gives a 1 Hz resolution at C = 1 s without padding.

5. **Release velocity uses smoothed positions.** `rel_v`, `rel_a`, `rel_dir`, `rel_inward` and `rel_since_reversal_ms` use the positions after the `metrics.speed_smoothing_ms` moving average of docs/11 §1, restricted to W[−C, 0]. Raw camera noise would give false velocity reversals. A segment is two consecutive valid samples with no uncovered gap. `rel_since_reversal_ms` is `null` when no sign change of the x or y velocity is in W[−C, 0]. A zero velocity component has no sign. docs/11 §3.2 gets these rules.

6. **Shift best uses the existing curve.** `shift_best_ms` and `shift_best_tenths` come from `shift_curve`. A tie goes to the Δ nearest to 0, so a hold that stays in the best zone does not report a large early Δ. The score is integer tenths (A16), so the key is `shift_best_tenths`. Without a scored point, both values are `null`.

7. **Release-quality weights in `MetricParams`.** `MetricParams` gets `release_weights: ReleaseQualityWeights`, taken from `metrics.release_quality_weights` by `from_settings`. The station still uses `MetricParams::default()`, so the default weights apply until `m8-metric-params`. `MetricParams` loses `Eq`, because the weights are `f64`. `release_quality` uses ring width w of the shot's target.

8. **Episode metrics are a core function.** `metrics::episode_metrics(points, target, start_us, end_us, params)` returns `{duration_s, last, whole}`. `last` runs the hold metrics on W[end − C, end]. `whole` runs them on W[start, end]. Both use the `core.hold` code with a reference time at the episode end, so the formulas are the shot formulas. `whole` builds its `MetricParams` directly, because an episode can be longer than the 5000 ms schema limit of `metrics.control_time_ms`. The station calls the function in the episodes query for each stored non-shot episode. It reads the samples with `aim::read_points(start, end)` and uses the stored control time of the session (`correction::stored_control_ms`), or the default.

9. **No new ADR.** The change adds no dependency and no architectural pattern.

## Risks / Trade-offs

- [The new analyzers add cost on each live update] → Decision 4 keeps the spectrum at about 4 000 complex multiplications per call. A new core benchmark (`cargo bench -p oosst-core --bench metrics`) measures `shot_metrics`. All new metrics together made a call 2.07 times slower (36.7 µs to 75.3 µs). So `MetricParams` has an `extended` flag (default true), and `live_metrics` sets it to false. The live view shows none of the extended metrics. The live path is back at 35.4 µs. Shot metrics, history and recompute still compute every metric.
- [Sampled traces differ from the continuous formulas] → The MV values come from the 100 Hz samples with the forward-hold weights. The tolerances in the specs cover the difference, and the vectors avoid samples close to a zone edge.
- [The episodes query reads samples for each episode] → Only stored non-shot episodes are read. Sessions have few of them.
- [The change can pass 800 changed lines] → The registry entries are long. If the code passes 800 lines, the episode metrics and the station part move to their own change before the analyzer work starts.

## Migration Plan

No data migration. Metrics are derived (A9). History recomputes them on read, so saved sessions show the new metrics.
