# Design

## Context

See `proposal.md` for the reason.

Current state:

- `MetricParams` has the control time, the S2 window, the speed smoothing, the episode gap, the follow-through window, the release-quality weights and the `extended` flag (`m8-metric-engine`). `MetricParams::from_settings` exists, but no station code calls it.
- `shot_metrics(points, target, shot, shot_us, previous_us, center, params)` takes one centre: the 10a0 centre. `core.timing` always uses the card rectangle for T. `core.position` always gives `da_mm` = ‖P_s‖.
- The session actor (`session_actor/shots.rs`) uses `MetricParams::default()` and `session_center()`: the MPI of all shots that count in results, of every kind. `patch_mpi_metrics` recomputes the metrics of each shot when a valid shot changes the MPI, and sends one `shot.metrics_patch`.
- History (`history/mod.rs`, `session_metrics` and the shot detail) and the recompute job (`history/recompute.rs`) use `MetricParams::default().with_control_ms(..)` and the group MPI of the valid shots.
- The station stores the session settings in `session.settings_json`. The session actor holds them as `self.settings`.
- The settings keys have scope `Session`: the values are fixed when the session is created (appendix A).
- The core has no correlation function. `analysis.min_n_correlation` (client scope, default 5) exists in the schema.

## Goals / Non-Goals

**Goals:**

- One implementation of each mode and of the centres, in the core (A2).
- The live session, History and the recompute job give the same values for the same stored data and settings.
- Few changes at the existing `shot_metrics` call sites.

**Non-Goals:**

- The live trace metrics of the web client (see `proposal.md`, out of scope).
- A UI for the modes or for the correlation.

## Decisions

1. **Modes in `MetricParams`.** `MetricParams` gets `aiming_zone`, `ten_a_center` and `da_mode`. `from_settings` copies them from `MetricsSettings`. `MetricParams::default()` stays equal to the schema defaults (A3).

2. **Centres as one value.** A new `ShotCenters { ten_a: (f64, f64), mpi: (f64, f64) }` replaces the `center` argument of `shot_metrics` and `ShotContext::new`. It implements `From<(f64, f64)>` (both centres equal), so the existing callers and tests that pass a tuple still compile. `core.position` reads `mpi` for `mpi_to_shot`. Alternative: a second tuple argument. Rejected: it changes every call site and test.

3. **The core computes the centres.** `metrics::shot_centers(shots: &[CenterShot], mode) -> Vec<ShotCenters>`. A `CenterShot` has the position, the kind, a series key and a `valid` flag. The kind groups are those of docs/11 §2.2: match and practice, sighter, calibration.
   - `mpi` is the MPI of the valid shots of the shot's kind group, with the shot.
   - `ten_a` follows the mode: the same group MPI (`mpi_session`), the MPI of the valid shots of the same series key and kind group (`mpi_series`), or the MPI of the earlier valid shots of the group, or (0, 0) when there are none (`mpi_causal`).
   - For `aap`, the value from `shot_centers` is not used: decision 4 applies.
   - A shot that is not valid gets the centres of its group without itself.

4. **The `aap` centre comes from the control window.** When `ten_a_center` is `aap`, `ShotContext` computes the AAP first, from a time-weighted mean over W[−C, 0] that does not depend on the centre. It then uses the AAP as the 10a0 centre of the window sums. The AAP formula is the one of docs/11 §2.4.

5. **Aiming zone in `core.timing`.** T keeps its current rule: the start of the last continuous stay inside the zone, where gaps shorter than `episode_gap_ms` do not end the stay. Only the inside test changes:
   - `card`: the card rectangle (as now).
   - `scoring_area`: the distance from the centre is at most S_min, the outermost ring radius plus the projectile radius.
   - `black_x2`: the distance from the centre is at most the black diameter.
   - `episode`: each valid sample is inside, so T starts at the first sample of the episode.

6. **DA in `core.position`.** `center_to_shot`: ‖P_s‖. `aap_to_shot`: the `aap_dev_mm` value. `mpi_to_shot`: ‖P_s − mpi‖. `aap_dev_mm` and `aap_off_mm` do not change.

7. **Station wiring.**
   - The session actor builds `MetricParams::from_settings(&self.settings.metrics, &self.settings.trace)` and the centres from `shot_centers`. The series key is the (run, kind, series index) of the shot. `patch_mpi_metrics` stays as it is: it recomputes each shot with fresh centres, so the series and causal modes also stay correct.
   - History reads the `metrics` object of `settings_json` (the schema defaults when the column is `NULL` or has no `metrics` key). It applies the control time of the request or of the last recompute with `with_control_ms`. The same helper serves `session_metrics`, the shot detail, the recompute job and the episode metrics.

8. **Correlation in the core.** `metrics::correlation(xs: &[Option<f64>], ys: &[Option<f64>], min_n: u32) -> Correlation { n, r, slope, intercept, p_value }`. It uses only the pairs with two finite values. Below `min_n`, or when a list has no variance, every field except `n` is `None`. The p-value is the two-sided Student t probability with df = n − 2: p = I_x(df/2, 1/2) with x = df / (df + t²). I_x is the regularized incomplete beta function, from a continued fraction (modified Lentz) and `libm::lgamma` (A15). |r| = 1 gives p = 0. `oosst-wasm` exports `correlation_json(xs_json, ys_json, min_n)`. The caller passes `analysis.min_n_correlation`, because that key has client scope. Alternative: a statistics crate. Rejected: a new dependency for one function.

9. **No new ADR.** The change adds no dependency and no architectural pattern.

## Risks / Trade-offs

- [Saved sessions show other 10a0 values after the update] → The old centre included sighters in the MPI. docs/11 §2.2 always required kind groups. Metrics are derived (A9). History recomputes them on read, and the recompute job stamps the core version.
- [A broken `settings_json` blocks History reads] → The helper falls back to the schema defaults and logs a warning (A10). It does not fail the read.
- [The live trace view and the shot table can differ when a session uses non-default modes] → `openspec/GAPS.md` lists this until the client gets the session metric settings.
- [The change can pass 800 changed lines] → The correlation (decision 8) has no dependency on the rest. If the code passes 800 lines, it moves to its own change.

## Migration Plan

No data migration. Old sessions without `metrics` in `settings_json` use the schema defaults.
