# 11 — Metrics and Analytics

This document defines every metric the system computes. It covers the classic shot parameters, extended stability and release metrics, group and session statistics, the analysis graphs, and history aggregates. All metrics are implemented as **analyzers** registered in the core's metric registry (`18-extensibility-and-future-sensors.md` §5). The UI shows them generically.

The classic definitions follow the public descriptions of commercial optical trainers. Where such descriptions disagree, the conflict is noted and the behaviour is made **configurable**, with a documented default.

---

## 1. Conventions

- **Inputs per shot:**
  - The shot's episode aim samples: valid samples only, so spikes and rejected samples are excluded. A short gap counts as covered time (see **Time weighting**).
  - The shot time t_s and the shot point P_s (`09-shot-detection-and-av-sync.md` §7).
  - The target geometry: S10 and ring width w (`07-targets-and-scoring.md`).
  - Previous shots.
- **Windows** are relative to the shot. `W[a, b]` contains the samples with `t_s + a ≤ t ≤ t_s + b` (ms).
- **Time weighting.** Each valid sample i represents the interval [t_i, t_{i+1}), clipped to the window, where t_{i+1} is the next valid sample's time. If t_{i+1} − t_i is more than the **gap limit**, the sample represents only the gap limit; the rest is *uncovered*. The gap limit is 2.5 × the median period of the valid samples of the shot (`metrics::window::max_gap`). One function has this rule for all windows (`metrics::window::Samples::for_each_weighted`). This is the `auto` value of `trace.interp_max_ms`, measured from the samples. The metrics do not read `trace.interp_max_ms`: a stored session must give the same values after that setting changes, and the setting only controls the shot position (`09` §7) and the joins of the trace (`08` §6.3). Durations always come from **µs timestamps**. Never assume a fixed frame period.
- **Coverage** = covered time / window length. If coverage < 80 %, the metric gets the quality flag `low_coverage` but is still reported. A window without covered time gives no value (`null`) for a time share, a speed and a trace length.
- **Path length** uses positions smoothed by a centred moving average over `metrics.speed_smoothing_ms` (default 20 ms), **restricted to samples inside the metric window**. Near the window edges the kernel's half-width shrinks **symmetrically** to the distance from the edge, so edge samples are unsmoothed. Samples outside the window, for example after the shot, never influence a pre-shot metric. The smoothing suppresses measurement noise, which would otherwise inflate speeds. Segments across uncovered gaps are not counted.
- **Percent-in-zone metrics** (`p10_0`, `p10a0`, `p10_5`, `p10a5`, `hold_ratio_pct`) = 100 × (covered time inside the zone within the window) / (**covered** time within the window). Uncovered gaps reduce coverage (and can set `low_coverage`) but are never counted as "outside".
- **Control interval C** = `metrics.control_time_ms` (default **1000 ms**, user-adjustable, as in classic trainers). A change applies to the next session. A stored session keeps its value in `settings_json`. History and the recompute job take the control time from their request: History sends the "Control window" of the browser. A recompute request without a control time uses the default.
- Units: mm (nominal), ms or s, mm/s, %.

## 2. classic shot parameters (shot table columns)

The keys are the registry keys (§2.6). `no`, `d` and `r` are columns of the shot table itself. The core defines the default columns of the shot table once (`metrics::SHOT_TABLE_COLUMNS`, WASM `shot_table_columns_json`): the rows with ✓. The metric selection of History has its own default, the `default_visible` keys of the registry (§2.6, FR-MET-011), because it shows metric values without the shot data.

| Key | Column | Unit | Definition | Shot table default |
|---|---|---|---|---|
| `no` | **No** | — | Shot number (`12` §4) | ✓ |
| `d` | **D** | glyph / deg | Direction (`dir_deg`) of the shot from the target centre: θ = atan2(x, y) clockwise from 12 o'clock. Shown as an 8-way arrow; the detail view shows θ and the clock position. | ✓ |
| `r` | **R** | ring | Score in the client's display mode (decimal/integer), with an X marker | ✓ |
| `aiming_time_s` | **T** | s | **Aiming time** (§2.1) | ✓ |
| `p10_0` | **10.0** | % | Share of the **covered** control interval W[−C, 0] with the aim point inside the **10.0 zone**: d(t) ≤ S10, the region where a shot would score ≥ 10.0 | ✓ |
| `p10a0` | **10a0** | % | Share of the **covered** control interval inside a circle of radius S10 centred on the **absolute-ten centre** c_a (§2.2) | ✓ |
| `s1_mm_s` | **S1** | mm/s | Mean aim-point speed over W[−1000, 0]: path length / covered time. The window is fixed; the control time does not change it. | ✓ |
| `s2_mm_s` | **S2** | mm/s | Mean aim-point speed over the S2 window W[−`metrics.s2_window_ms`, 0] (default 250 ms) | ✓ |
| `da_mm` | **DA** | mm | Distance metric, configurable (§2.3). Default: distance between the **target centre and the shot** | ✓ |
| `l_mm` | **L** | mm | Trace length over the control interval W[−C, 0] | optional |
| `l250_mm` | L/250 | mm | Trace length over the S2 window (250 ms by default, as in the classic column) | optional |
| `p10_5` | 10.5 | % | As 10.0, but the zone scores ≥ 10.5: d ≤ S10 − 0.5·w (AR 1.25 mm, AP 4.0 mm). This is the classic "steadiness in 10.5". | optional |
| `p10a5` | 10a5 | % | As 10a0, with the 10.5 zone radius | optional |
| `aap_dev_mm` | AAPd | mm | Distance between the **average aiming point** (AAP, §2.4) and the shot point. This is the classic "distance between average aiming point and shot hole", a release/trigger-control indicator. | optional |
| `aap_off_mm` | AAPc | mm | Distance from the AAP to the target centre ("accuracy of aiming" for this shot) | optional |
| `interval_s` | Δt | s | Time since the previous valid shot of any scoring kind | optional |

The "previous valid shot" of `interval_s` is the latest shot before the shot that counts in the results. A deleted, excluded, rejected or calibration shot is not a valid shot. The core function `metrics::previous_shot_us` gives it, and the live session, History and the recompute job use it (FR-MET-002, Q-MET-5).

### 2.1 Aiming time T
`T = t_s − t_enter`. Here t_enter is the start of the **last continuous stay** of the aim point inside the **aiming zone** before t_s. Tracking gaps shorter than `trace_gap_ms` (HOLD_LOST) do not interrupt the stay.

`metrics.aiming_zone` options:

| Option | Zone |
|---|---|
| `card` (**default**, classic: "from entering the target") | The target card rectangle (`card.width_mm` × `card.height_mm`, centred) |
| `scoring_area` | Circle of radius S_min (outermost scoring radius) |
| `black_x2` | Circle of radius 2 × black radius |
| `episode` | From the episode start (first visibility) |

The inside test of `scoring_area` is ‖p‖ ≤ S_min, where S_min is the outermost ring radius plus the projectile radius. The inside test of `black_x2` is ‖p‖ ≤ the black diameter. With `episode`, every valid sample is inside. Gaps shorter than `trace_gap_ms` do not end the stay for any option.

*Added 2026-12-25 (`aiming-time-whole-run`):* T is the only per-shot metric without a fixed window. The live session therefore gives the metrics all samples of the aiming run, not only the control time. The live value and a read of the stored session are equal. The live trace keeps at least 19 000 samples, so a live T has a limit of about 190 s at 100 fps. A recompute in History uses all stored samples.

### 2.2 Absolute-ten centre c_a (10a0)
The classic definition of 10a0 is the share of time inside an imaginary 10 ring drawn around the shooter's **average shot coordinate**, shown as a yellow cross. `metrics.ten_a_center` options:

| Option | Centre |
|---|---|
| `mpi_session` (**default**) | MPI of all valid shots of the session in the same **kind group**, **including** this shot. Kind groups: (1) `match` and `practice` shots; (2) `sighter` shots; (3) `calibration` shots. Values are recomputed whenever the group's MPI changes, and broadcast as one batched `shot.metrics_patch` message (`17` §3.6), not per-shot updates. After the session ends, every value is consistent with the final MPI. |
| `mpi_series` | MPI of the shot's series |
| `mpi_causal` | MPI of the *previous* shots only (the target centre if none). Values never change after the shot; this was the behaviour of earlier prototypes. |
| `aap` | The shot's own AAP. Pure hold steadiness, independent of sight offset. |

The core computes the centre of each shot (`metrics::shot_centers`). `mpi_series` uses the valid shots of the same series and kind group. A shot that is not valid gets the centre of its group without itself. The core also gives each shot the MPI of its kind group, for `da_mode` = `mpi_to_shot`.

### 2.3 DA
Trainer documentation differs: one manual says "distance between the centre of the target and the centre of the shot"; another says "distance between average aiming point and shot hole". The default is the first definition. `metrics.da_mode` options:

| Option | Meaning |
|---|---|
| `center_to_shot` (**default**) | d = ‖P_s‖ |
| `aap_to_shot` | Same as `aap_dev_mm` |
| `mpi_to_shot` | Distance from the shot to the session MPI of the shot's kind group (§2.2) |

The registry name of `da_mm` is "DA distance" and its help text gives the three options, because the name is the same for each option. Both `aap_dev_mm` and `aap_off_mm` are always available as separate columns, so no information depends on the DA setting.

### 2.4 Average aiming point (AAP)
AAP = time-weighted mean of the aim positions over W[−C, 0]. It is stored as the metrics `aap_x_mm` and `aap_y_mm`.

### 2.5 Follow-through
| Key | Definition |
|---|---|
| `followthrough_mm` | ‖mean(p over W[0, +250]) − P_s‖ (mm). Movement right after the release. |
| `ft_speed_mm_s` | Mean speed over W[0, +`metrics.followthrough_ms`] (default 500 ms) |
| `ft_return_mm` | ‖mean(p over W[+250, +followthrough_ms]) − AAP‖ (mm). Whether the aim returned to the hold area. |

A shot with the fire mode `cartridge` has recoil. Its metric row has the flag `recoil` = true, and the averages of the statistics (§4) leave out its follow-through values. Its other values count. A shot without a fire mode of its own uses the fire mode of the session when the session has only one. A row that an older core computed has no flag until the next recompute; the History reads compute the rows again, so they have it.

### 2.6 Registry keys (implementation)
The core registers every per-shot metric with a key, a name (`label`), a unit, a short header, a number of decimals, a help text and its analyzer (`oosst_core::metrics::DEFINITIONS`). The analyzers are:

| Analyzer | Keys |
|---|---|
| `core.timing` | `aiming_time_s` (T), `interval_s` (Δt) |
| `core.hold_zone` | `p10_0`, `p10a0`, `p10_5`, `p10a5`, `coverage_pct`, flag `low_coverage` |
| `core.speed` | `s1_mm_s`, `s2_mm_s`, `l_mm`, `l250_mm`, `s2_coverage_pct` |
| `core.position` | `da_mm`, `dir_deg`, `aap_x_mm`, `aap_y_mm`, `aap_dev_mm`, `aap_off_mm` |
| `core.hold` | `hold_mr_mm`, `hold_sd_x_mm`, `hold_sd_y_mm`, `hold_sd_mm`, `hold_ellipse_area_mm2`, `hold_ellipse_angle_deg`, `hold_ratio_pct`, `hold_freq_hz`, `settling` |
| `core.follow_through` | `followthrough_mm`, `ft_speed_mm_s`, `ft_return_mm` |
| (each row) | flag `recoil` (§2.5) |
| `core.release` | `rel_v_mm_s`, `rel_a_mm_s2`, `rel_dir_deg`, `rel_inward`, `rel_since_reversal_ms`, `coord_slope_mm_s`, `shift_best_ms`, `shift_best_tenths`, `release_quality` |

- `hold_sd_x_mm` and `hold_sd_y_mm` are the time-weighted population SDs of x and y about the AAP over W[−C, 0]. They use the AAP weights.
- `ef_trace` (§4) pools these SDs over the shots, with the covered control time as the weight. The result is equal to sd_x / sd_y of all pooled samples.
- `ft_return_mm` needs `metrics.followthrough_ms` > 250 ms. Without samples in the window, a follow-through value is `null`.
- The `core.hold` window is W[min(−C, −3000), 0], because `settling` reads W[−3000, 0]. The `core.release` window is W[−C, +100], because the shift curve reads up to +100 ms.
- A §3 metric without enough valid samples is `null`. The other metrics of the shot keep their values.
- The live trace metrics (`13` §5) do not compute the §3 metrics. The live view shows none of them, and they double the time per call. Shot rows, history and recompute compute every metric.
- *Settings of a session (2026-12-22, `live-metric-settings`, FR-MET-002):* a session keeps the `metrics.*` values and `trace.trace_gap_ms` of its creation (scope Session, appendix A). A later change applies to the next session, so all shots of a session have the same windows, live, in a History read and in the recompute job. The snapshot of the session has these values in `metric_settings` (`17` §3.4). The client gives them to `oosst-wasm` (`set_metric_settings_json`), so the live trace metrics use them too. Without a session, the live trace uses the station settings. The control time of the live trace comes from the "Control window" select of the client. Its 10a0 centre is the session MPI, or the AAP with `ten_a_center` = `aap`; the shot row has the exact centre of the other options.
- *Added 2026-12-28 (`rapid-fire-series`, FR-TRK-006):* one trace can have several shots. The metrics of a shot use only the samples after the previous counted shot. T of the second shot of a rapid-fire series thus starts after the first shot, and W[−C, 0] is shorter than C when the interval is shorter. `low_coverage` marks these shots. The follow-through window of a shot is not cut: it can contain the next shot.
- *Metric presets (2026-12-16, `metric-presets`, FR-MET-011):* the core defines the default selection and three presets of visible metrics once (`oosst_core::metrics::metric_presets`, `PRESET_SETS`). `oosst-wasm` gives them to the UI (`metric_presets_json`). Each preset shows its keys in registry order.

| Preset | Keys |
|---|---|
| Default | the keys with `default_visible`: `aiming_time_s`, `p10_0`, `p10a0`, `s1_mm_s`, `aap_dev_mm` |
| Aiming (§2.1, §2.2, §3.1) | `aiming_time_s`, `p10_0`, `p10a0`, `p10_5`, `s1_mm_s`, `l_mm`, `hold_mr_mm`, `hold_sd_mm`, `hold_ratio_pct`, `settling` |
| Shot release (§2.5, §3.2) | `s2_mm_s`, `l250_mm`, `followthrough_mm`, `ft_speed_mm_s`, `rel_v_mm_s`, `rel_a_mm_s2`, `rel_dir_deg`, `rel_inward`, `coord_slope_mm_s`, `release_quality` |
| Scoring (§2.3, §2.4, §3.2) | `da_mm`, `aap_dev_mm`, `aap_off_mm`, `interval_s`, `dir_deg`, `shift_best_ms`, `shift_best_tenths` |

A preset sets the visible metrics only. User-defined presets are out of scope (`21` Q-MET-6).

## 3. Extended metrics (S priority; registered, optional columns)

### 3.1 Hold stability over W[−C, 0], relative to the AAP
| Key | Definition |
|---|---|
| `hold_mr_mm` | Mean radius: mean ‖p − AAP‖ |
| `hold_sd_mm` | SD of that radius |
| `hold_ellipse_area_mm2` | π·a·b with semi-axes a, b = 2·√λ₁, 2·√λ₂ (eigenvalues of the time-weighted position covariance; the 2σ ellipse) in mm² |
| `hold_ellipse_angle_deg` | Orientation of the major axis (deg) |
| `hold_ratio_pct` | Share of time within radius S10 of the AAP |
| `hold_freq_hz` | Dominant sway frequency: FFT peak in 1–20 Hz of the detrended x and y (pooled), if C ≥ 1 s; zero-crossing estimate otherwise |
| `settling` | mean‖p − AAP‖ over W[−3000, −1500] divided by the same over W[−1500, 0]. > 1 means the hold improves towards the shot. |

Implementation rules (`core.hold`):
- The keys are `hold_mr_mm`, `hold_sd_mm`, `hold_ellipse_area_mm2`, `hold_ellipse_angle_deg`, `hold_ratio_pct`, `hold_freq_hz` and `settling`. All use the time weights of the AAP (§1).
- `hold_ellipse_angle_deg` is the direction of the major axis, clockwise from 12 o'clock, in [0, 180). A horizontal major axis gives 90.
- `hold_freq_hz`: the detrended x and y (least-squares line removed) are resampled on a uniform grid at the median valid sample period, with linear interpolation. The DFT power (x and y power added) is evaluated at 1 Hz steps from 1 Hz to 20 Hz, then at 0.1 Hz steps within ±1 Hz of that peak. This is a zero-padded FFT peak search at a fraction of the cost. A tie keeps the lower frequency. The search ends at half of the sample rate when this is below 20 Hz, for example at 15 Hz for 30 fps (*2027-01-01*, `sway-below-half-rate`): above it, the power is only the image of a lower frequency. If C < 1000 ms, the value is the zero-crossing estimate: f = sign changes / (2 · covered duration), mean of x and y. With fewer than 10 valid samples, the value is `null`. A grid of more than 1 000 000 points (an imported trace with a very long time without samples) gives no frequency.
- `settling` is `null` when one of its two windows has no covered time, or when the mean distance in the last window is 0.

### 3.2 Release analysis
| Key | Definition |
|---|---|
| `rel_v_mm_s` | Speed over the last 3 sample segments before t_s (mm/s) |
| `rel_a_mm_s2` | Change of speed between the last two segments divided by the mean segment duration (mm/s²). Large values indicate a flinch. |
| `rel_dir_deg` | Direction of motion at release (deg, clockwise from up) |
| `rel_inward` | 1 if the distance to the AAP is decreasing at release |
| `rel_since_reversal_ms` | Time since the last sign change of the x or y velocity component (the more recent of the two) |
| `coord_slope_mm_s` | "coordination": slope of a linear regression of R(t) = ‖p(t)‖ over W[−200, 0] (mm/s). Faster growth means poorer release timing. |
| `shift_best_ms`, `shift_best_tenths` | "shift curve": evaluate the decimal score of p(t_s + Δ) for Δ ∈ [−1000, +100] ms in 10 ms steps, and report the Δ that scores best and that score. A large gain at small negative Δ means a late release. |
| `release_quality` (*experimental*) | `100 − min(30, 6·v_w) − min(20, 0.2·|a_w|) − min(20, 4·aapdev_w) + 5·inward − min(15, 3·mr_w)`, clamped to [0, 100], where the subscript _w means the value divided by ring width w (in rings, rings/s or rings/s²). The weights are configurable. |

Implementation rules (`core.release`):
- The keys are `rel_v_mm_s`, `rel_a_mm_s2`, `rel_dir_deg`, `rel_inward` (1 or 0), `rel_since_reversal_ms`, `coord_slope_mm_s`, `shift_best_ms`, `shift_best_tenths` and `release_quality`.
- The release velocity uses the positions after the `metrics.speed_smoothing_ms` moving average (§1), restricted to W[−C, 0]. Raw camera noise would give false velocity reversals. A segment is two consecutive valid samples with no uncovered gap.
- The velocity of a segment is the difference of its two smoothed positions divided by the difference of the mean times of the samples in the two averages. Thus the time between the last frame and the shot does not change the speed, the acceleration and the release quality of a constant motion (*2027-01-01*, `release-between-frames`). When the two averages have the same samples, the velocity uses the two samples.
- A velocity component of zero has no sign. `rel_since_reversal_ms` is `null` when W[−C, 0] has no sign change.
- `shift_best_tenths` is the best decimal score in integer tenths (A16). A tie goes to the Δ nearest to 0. Without a scored point, both shift values are `null`.
- `release_quality` uses the weights of `metrics.release_quality_weights` and the ring width w of the shot's target.

### 3.3 Ballistic lead ("ballistic lead coefficient")
Some commercial trainers have a "ballistic lead coefficient" (default 12, unit not documented). It is the time from the click to the pellet exit: the lock time and the barrel time (Q-PAR-1, decided 2026-11-27). OOSST models this time with `shot.delay_us.<fire_mode>`: the shot position is the recorded trace at the click time plus the delay (`09` §6.1). FR-PAR-014 changes the delay after the session. There is no separate lead setting: the former lead setting is removed, and the station removes it from a stored settings document.

### 3.4 Non-shot episodes (holds without a shot)
For every stored non-shot episode, the §3.1 metrics are computed over its last C ms, over its steadiest C ms and over its whole duration. Its duration is also reported. The *hold drill* preset (`12` §5) uses these.

*Added 2027-01-01 (`steadiest-hold`):* the steadiest C ms is the window of C ms with the smallest `hold_mr_mm`. The windows start at steps of C / 10 from the start of the episode. A window counts when it has samples for at least 90 % of its time. An episode without a shot ends when the gun goes off the target, so its last C ms have this movement and not the hold. Thus History shows the steadiest C ms.

C is the control time of the last recompute of the session, or the schema default when there is none. The whole-duration values are not limited by the 5000 ms range of `metrics.control_time_ms`. Shot episodes and episodes without stored samples have no episode metrics. `GET /api/v1/sessions/{id}/episodes` returns them (`17`).

## 4. Group and session statistics

**Scope:** any set of valid shots (series n, phase, session, custom selection, kind filter).

| Key | Definition | classic equivalent |
|---|---|---|
| `n` | Number of shots | Number of match shots |
| `total_int`, `total_tenths` | Sums of counted values (`07` §4.5); tenths are integers | Integer result / Fractional result ("as in final") |
| `avg_tenths`, `avg_int` | Means (avg_tenths is a real number in tenths, displayed /10 with 2 decimals) | Averaged shot result |
| `ring_counts`, `x_count` | Count per ring; inner tens | — |
| `best_tenths`, `best_shot`, `worst_tenths`, `worst_shot` | Highest and lowest decimal score and the shot of each (`session_stats::ScoreSummary`) | Best shot / worst shot |
| `sd_tenths` | Sample SD of the decimal scores, in tenths | — |
| `mpi_x`, `mpi_y`, `mpi_off`, `mpi_dir` | Mean point of impact, its distance and direction from the centre | Result for the group relative to the target centre |
| `es` | Extreme spread: max pairwise centre distance | Diametrical dispersion |
| `mr` | Mean radius from the MPI | — |
| `r50` | Median radius from the MPI | — |
| `sd_x`, `sd_y`, `sd_r` | Sample SDs. Radial SD = √(sd_x² + sd_y²). | — |
| `mec_r`, `mec_x`, `mec_y` | Minimum enclosing circle of the shot centres (Welzl). Drawn with radius + r_p. | Group circle |
| `ef_shots` | (max x − min x)/(max y − min y) | Elliptical factor (shots) |
| `ef_trace` | sd_x / sd_y of the pooled control-interval samples relative to each shot's AAP | Elliptical factor (tracings) |
| `aim_stability` | Extreme spread of the AAPs of the shots | Stability of aiming |
| `aim_accuracy` | ‖mean(AAP)‖ | Accuracy of shooting |
| `avg_<metric>`, `sd_<metric>` | Mean and SD of each per-shot metric (T, p10_0, p10a0, S1, S2, DA, L, …) | Average steadiness in 10.0, average length of tracing, … |
| `duration_s` | Time from the first to the last shot of the scope | Total shooting time |
| `avg_time_per_shot_s` | duration / (n − 1) | Average time per shot |
| `interval_stability_pct` | 100·max(0, 1 − SD(Δt)/mean(Δt)), using the sample SD of the time intervals between consecutive shots | Stability of time interval between shots |
| `best_series`, `worst_series` | By total. The worst series is a complete series (*2026-12-27*): a series that is not full has a low total. Ties go to the earliest series. The series table shows no mark when one series is both (*2027-01-01*). | — |
| `median_tenths`, `best`, `worst` | Median decimal score; best and worst shot (ties: earliest shot) | — |
| `decimal_buckets` | Shot counts in half-point decimal buckets 10.5+, 10.0–10.4, 9.5–9.9, 9.0–9.4 and one bucket below 9.0 | — |
| `series[]` | Per series (the series of the session, else 10 shots). `complete`: the series has at least the shots of its window, or the `series_size` shots of its preset phase (`12` §3.1, §4), else of the options. Values: shots, integer and decimal total, average, best, worst, X count, MPI, MR, ES | Series results |

**Two targets** *(2027-01-01, `target-group-statistics`, FR-MET-004)*. In a session with a target swap (`12` §3.4), the coordinates of a shot belong to its target. So the values from `mpi_x` to `aim_accuracy` of this table use the shots on one target only. The statistics panel uses the target of the last shot of the scope and names it. The comparison and the mean radius of Progress also use the target of the last result shot. The end summary shows these values for each target. The scores, the totals and the times use all shots of the scope.

**Directions** *(2027-01-01, `direction-averages`, FR-MET-005)*. `dir_deg` and `rel_dir_deg` start again after 360°, and `hold_ellipse_angle_deg` after 180°. The sum of such values has no meaning: shots at 359° and 1° are both at 12 o'clock, but the sum gives 180°. For a metric with the period P (`metrics::angles`):

- mean = atan2(Σ sin φᵢ, Σ cos φᵢ) · P / 2π in [0, P), with φᵢ = 2π · vᵢ / P. When the directions cancel out (the length of the sum is at most 10⁻⁹ · n), there is no mean, and the aggregate is left out.
- SD = √(Σ δᵢ² / (n − 1)). δᵢ is the shortest turn from the mean to vᵢ, in (−P/2, P/2].
- Range: from the value with the smallest δ to the value with the largest δ, clockwise.
- Difference of two values (session comparison): the shortest turn.

The moving averages of a trend, the session values of the progress chart and the values of a week or a month use the same mean. Test vector: 350, 20 and 5 give the mean 5, the SD 15 and the range 350 to 20.

The core computes all of these in one call (`session_stats::session_statistics`, WASM `session_statistics_json`). Each series and each phase (engine run) also has its ring counts and the n, mean and sample SD of every metric (FR-MET-005). `session_stats::metric_trend` (WASM `metric_trend_json`) gives the trend of any metric versus the shot number with the same rules as the score trend; shots without the value are left out (FR-MET-007). Metric aggregates include every finite numeric per-shot metric (booleans and nulls are skipped), in metric-registry order. The sequence/trend analysis (§5) uses a trailing moving average (fewer than 5 shots at the start), a cumulative average, and first-half vs second-half means over the first and last ⌊n/2⌋ shots.

## 5. Analyses and graphs

*(2026-12-25, `history-refresh`)* Each graph of this section uses one target. In a session with a target swap, the graphs use the shots of the scope on the target of the selected shot. A model session gives the shots on its first target.

| Graph | Content | classic equivalent |
|---|---|---|
| **Trace** | Target with the coloured trace (`13` §10.2), single shot or **all traces** of a scope overlaid | Trace (F5), All traces |
| **Distance** | R(t), X(t), Y(t) versus time relative to the shot. The time lanes of the replay show them for the selected shot, with ring reference lines on R. The scope graph shows the mean curves over the scope. | Distance curve (F6) |
| **Coordination** | Mean R(t) over the scope's shots, aligned at t_s, over [−2 s, +0.5 s], with the last 0.2 s highlighted and `coord_slope` statistics | Coordination curve (F7) |
| **Shift** | Mean decimal score of p(t_s + Δ) over the scope versus Δ ∈ [−1000, +100] ms | Shift curve (F8) |
| **Speed** | Mean speed versus time relative to the shot (mm/s) | Speed curve (F9) |
| **Intervals** | Bars: height = score, x position = shot time, so the spacing shows the pace. 10s are highlighted. | Intervals graph (F10) |
| **Probability** | Monte-Carlo estimate of the expected score distribution. Each shot's aim point gets a Gaussian projectile dispersion (σ_ammo, mm, user input), with 10 000 samples per shot. Shows the expected total and the share of each score. | Probability graph (F11) |
| **Correlation** | Scatter of any metric against any other (default T vs score). Pearson r, two-sided p-value (t-test, df = n − 2), regression line, n. Shown only when n ≥ 5. | — (OOSST addition) |
| **Sequence / trend** | Score (and any metric) versus shot number, with a moving average (window 5), series boundaries and first-half vs second-half means | — |
| **Score by aiming time** | Average score per T bucket (default 2 s buckets) | — |
| **Compare with model** | Overlay a second session ("model"; for example a best session or a coach's reference) on the Distance, Coordination, Shift and Speed graphs | Compare two trainings (Model) |

The scope curves of the scope graphs (`metrics::scope_curves`, FR-PAR-005) use the grid [−2000, +500] ms in 10 ms steps. Each shot's R, X, Y and smoothed speed are interpolated linearly between two samples of one run at each offset; there is no value across a break or a gap. The first and the last sample are also valid for one gap limit (§1) outside of the trace (*2026-12-30*). The curve is the mean over the shots with a value, with `n`. The mean shift curve (`metrics::mean_shift`) is the mean of the shot shift curves at each Δ. Both have no value where `n` is less than half of the largest `n` of the curve (*2026-12-30*, `mean-curve-edges`): the mean of the few shots that are left at the ends of the window jumps, and no shot has this movement. The probability (`metrics::probability`) uses `ChaCha8Rng::seed_from_u64(seed)` (the web uses the seed 1), a Gaussian offset with σ = `analysis.probability.sigma_ammo_mm` in x and y, and `analysis.probability.samples` samples per shot; σ = 0 scores each shot one time. The scope graphs with mean curves use at most the first 200 shots of the scope, and a text under the graph says so. Histograms and the score by aiming time use the core (`metrics::histogram`, `metrics::bucket_means`; WASM `histogram_json`, `bucket_means_json`). A histogram has 10 equal-width bins from the minimum to the maximum (⌈√n⌉ bins for fewer than 10 values); the last bin includes the maximum; equal values give one bin of width 1. Bucket means use the buckets [k·w, (k+1)·w) of the x value (w = `analysis.aiming_time_bucket_s`) and list only non-empty buckets. The core computes the correlation (`metrics::correlation`, WASM `correlation_json`). It uses only the pairs with two finite values; n counts them. When n < `analysis.min_n_correlation` (default 5), or a list has no variance (all its values are equal), r, the slope, the intercept and p are `null`. The p-value is I_x(df/2, 1/2) with x = df / (df + t²), the regularized incomplete beta function. |r| = 1 gives p = 0.

## 6. History and progress (per shooter)
- **Per-session aggregates** (cached in `session.summary_json`): average score per shot, totals for match presets, mean metrics and group statistics.
- **Progress charts:** any aggregate versus date, grouped by session, week or month, filtered by discipline, preset and fire mode.
- **Personal bests:** best total per preset (for example 60-shot qualification), best series, best average per 10 shots. They use the score display of the browser (`13` §1.3): in the integer mode the whole points decide.
- **Training volume:** shots per day (calendar heat-map) and dry vs live share.
- **Comparison** of two sessions side by side, including the model overlay of §5.

The core computes the progress values (`progress` module, FR-HIST-002…004; WASM `progress_json`, `personal_bests_json`, `training_volume_json`). Dates are days `YYYY-MM-DD`. The station gives the UTC day, and the browser changes it to the local day of `started_utc`, as the date filter of History does (*2026-12-23*). Grouping `session` keeps one point per session, in the order of the day, the start time (`started_utc`) and the session id, and the group has the `started_utc` of its session (`null` for a week or a month); `week` groups by ISO week (Monday start); `month` by calendar month; each group has n and the mean. Personal bests are per discipline and preset: the best total uses complete sessions only; the best series is the highest series total; the best average per 10 shots is total / shots × 10 of a session with at least 10 shots; ties keep the earliest session. The training volume covers the last 26 weeks to today: shots per day, and the dry share and the live share of the shots of sessions with a fire mode. The fire label of each shot counts (`dry_shots` of the input, FR-SHOT-015). An input without `dry_shots` counts all its shots by the fire mode of the session. The station gives the inputs with `GET /api/v1/history/progress` (`17`).

*Sessions with the simulator (2026-12-30, FR-HIST-006, `progress-simulator`):* these shots are no training. The progress values, the personal bests, the training volume and the "personal best" facts of the share image use the camera sessions. The user can include the simulator sessions in the Progress view. The share image of a simulator session compares it only with simulator sessions. The PDF report of such a session names the simulator.

*Result of a session (2026-12-23, FR-SCO-005, `history-totals`):* the result has the match shots, or the practice shots in a session without match shots. The core rule is `ShotKind::of_result`. The session list, the progress values, the personal bests and the totals of the PDF report use the counted values (`07` §4.5) and the series of the result shots. Sighters are only in the training volume and in their own series. The averages are total / shots. The ring counts, the best and worst shot, the median and the SD use the real scores. In the session info panel, the scope "Result" is the first one when the session also has other shots.

### 6.1 Highlights of a session (share image)
The share image (FR-REP-010, `13` §6.5) shows what went well in one session. The core selects the points (`highlights` module, WASM `session_highlights_json`). The input is the result shots, their metric rows and the progress entries of the same shooter. Each point is a fact from the stored shots, and the rule changes no value.

Each point has a weight from 0 to 100. The weight only sorts the points. The weight goes in a straight line from the first to the second limit. The automatic selection has at most 5 points: the 4 strongest points and the number of shots. The first one is the headline.

The core returns all points, also the ones below the condition with the weight 0, so the user can select them. A point that is a score also has its value in whole points. With `score_mode` = `integer`, all values, conditions and bests use whole points (`13` §1.3); there is then no point "10.9", and no best of all sessions when a session without the integer totals is in the comparison.

| Point | Condition | Weight |
|---|---|---|
| Best average of all sessions | ≥ 10 shots, and ≥ 3 other sessions of ≥ 10 shots with the same discipline, preset and fire mode | 100 |
| Best series of all sessions | the same | 96 |
| A shot of 10.9 | | 90 |
| Best shot | 5.0 to 10.8 | 30 to 66 (9.0 to 10.8) |
| Tens one after the other | ≥ 3 | 60 to 92 (3 to 10) |
| Each shot has the ring n or a higher one | n = 7, 8 or 9, ≥ 10 shots | 44 to 84 |
| Average | ≥ 8.0, ≥ 10 shots | 34 to 86 (8.0 to 10.4) |
| Total | average ≥ 8.0, ≥ 10 shots | 32 to 50 (8.0 to 10.4) |
| Best series | average ≥ 8.0, ≥ 2 complete series | 36 to 82 (8.0 to 10.4) |
| Time in the 10.0 zone in the control time | mean ≥ 50 %, ≥ 10 shots | 45 to 80 (50 % to 95 %) |
| Number of tens (a shot that counts 0 is no ten) | ≥ 3, and more than the longest run | 42 to 78 (0 % to 80 % of the shots) |
| Number of inner tens | ≥ 3 | 40 to 76 (0 % to 50 % of the shots) |
| Second half better than the first half | ≥ 0.2 per shot, ≥ 10 shots | 52 to 68 (0.2 to 1.0) |
| Number of shots | always | 20 to 60 (1 to 120) |

The automatic selection leaves out a value that says little good, for example an average below 8.0. Sighters are not a result, so a session with only sighters has no best of all sessions.

### 6.2 Comparison with international results (share image)
The share image can compare the session with one result of `data/comparisons.json` (FR-REP-011). The core has the rule (`comparison` module, WASM `session_comparisons_json`). A result is a record (one score) or a field (all scores of a competition), with its discipline, its number of shots N, its scoring and its public source. The file has no names of athletes.

- The results with the discipline of the session apply. A session without a discipline uses the results with its target; only the 10 m events have a target in the file. The session needs ≥ 10 shots.
- `S` = total of the session in the scoring of the result (whole points or tenths, `07` §4.5). For a session of n shots, the score of the comparison is `floor(S × N / n)`. With n ≠ N, the image says that the score is the average over N shots.
- Percent = score / best score of the result, rounded down to 0.1 %.
- Average of a field = mean of its scores, rounded to 0.1.
- Place in a field = 1 + the number of higher scores, of (scores in the field + 1).
- The strongest comparison is the field with the largest share (athletes with an equal or lower score) / (athletes). With equal shares, the field with more athletes comes first, then the newer year, then the file order. When this share is 0 in all fields, the strongest comparison is the record with the highest percent. The core compares exact fractions.

| Session | Result | Comparison |
|---|---|---|
| 60 shots, 575 points | Paris 2024, 10 m air pistol men (33 scores, best 584) | 575, 98.4 %, place 14 of 34 |
| 30 shots, 289 points | the same | 578, place 7 of 34 |
| 40 shots, 383 points | the same | 574 |

The user can import an own document (FR-REP-012). It has the schema of `data/comparisons.json`. Its results come after the built-in ones, and a result with a known `id` replaces the built-in one. A document has at most 5000 results, and a result has at most 1000 scores. `kind` is `record` (one score) or `field`. `scoring` is `integer` or `decimal`, and `scores_tenths` has tenths in each case. `target_id` is optional.

To add a result to the project file, use the official result list, and write its address in `source`. The scores must be the final ones, from the highest to the lowest. A test checks the file.

## 7. Metric test vectors (synthetic, 100 Hz, AR target unless stated; S10 = 2.5 mm, w = 2.5 mm)

The table uses the registry keys without their unit suffix (`hold_mr` is `hold_mr_mm`), and the column names T, S1, S2, L and DA.

| ID | Trace (before shot; shot at the end) | Expected |
|---|---|---|
| MV1 | Stationary at (0, 0) for 2 s | p10_0 = 100, p10a0 = 100 (c_a = (0, 0)), S1 = S2 = 0, L = 0, AAP = (0, 0), DA = 0 |
| MV2 | Stationary at (3, 0) for 2 s; the session MPI is (3, 0) | p10_0 = 0; p10a0 = 100 |
| MV3 | Uniform circular motion, radius 1 mm, period 1 s, for 2 s | p10_0 = 100; S1 = 6.275 ± 0.06 mm/s (2π with 20 ms smoothing); L = 6.27 ± 0.06 mm; AAP ≈ (0, 0) ± 0.02; hold_mr = 1.00 ± 0.01 |
| MV4 | Linear motion from (−5, 0) to (5, 0) over the last 1 s (100 samples, 0.1 mm per step, stationary before). Forward-hold weighting: the sample at t_s has zero weight. | AAP = (−0.050, 0) ± 0.005; S1 = 10.0 ± 0.2; S2 = 10.0 ± 0.2; aap_dev = 5.050 ± 0.005; p10_0 = 51.0 ± 0.5 |
| MV5 | Aim enters the card area at t = −6.12 s and stays inside | T = 6120 ± 10 ms |
| MV6 | Shots at 0, 30, 120, 150 s | interval_stability_pct = 30.72 ± 0.01 |
| MV7 | Shots at (0, 0), (4, 0), (0, 3) | MPI (1.3333, 1.0); ES 5.0; MR 2.3061; R50 2.4037; MEC radius 2.5, centre (2, 1.5); ef_shots = 4/3 |
| MV8 | Correlation x = [1, 2, 3, 4, 5], y = [2, 4, 5, 4, 5] | r = 0.7746, slope 0.6, intercept 2.2, p = 0.124 |
| MV9 | MV1, but with two consecutive valid samples 50 ms apart (4 missing frames) inside the control interval; the gap limit is 25 ms (2.5 × 10 ms) | coverage = 97.5 % (25 ms uncovered), no `low_coverage` flag; p10_0 = 100 |
| MV10 | x = 3 cos(2π·4·t) mm, y = sin(2π·4·t) mm for 2 s; C = 1000 ms | hold_mr = 2.127 ± 0.01; hold_sd = 0.690 ± 0.01; hold_ellipse_area = 18.85 ± 0.1 mm²; hold_ellipse_angle = 90.0 ± 0.5°; hold_freq = 4.0 ± 0.1 Hz. With C = 500 ms (zero-crossing estimate): hold_freq = 4.0 ± 0.5 Hz |
| MV11 | Circle of radius 2 mm, period 1 s, from −3000 ms to −1500 ms; then a circle of radius 1 mm, period 1 s, up to the shot | settling = 2.00 ± 0.02; hold_ratio = 100 |
| MV12 | MV4 | rel_v = 10.0 ± 0.2 mm/s; rel_a = 0 ± 1 mm/s²; rel_dir = 90.0 ± 0.5°; rel_inward = 0; coord_slope = 10.0 ± 0.2 mm/s; shift_best_ms = −480; shift_best_tenths = 109; release_quality = 64.9 ± 0.5 (default weights) |
| MV13 | Circle of radius 3 mm, period 1 s, for 2 s | hold_ratio = 0; hold_mr = 3.00 ± 0.01 |
| MV14 | x = 2 sin(2π·t) mm, y = 0 for 2 s | rel_since_reversal_ms = 250 ± 10 |
| MV15 | Stored non-shot episode of 3 s: a circle of radius 2 mm for 2 s, then a circle of radius 1 mm for 1 s (period 1 s); C = 1000 ms | duration_s = 3.00; last-C and steadiest hold_mr = 1.00 ± 0.01; whole-duration hold_mr = 1.667 ± 0.01 |
| MV16 | AR: aim at (500, 0) from −12 s, (60, 0) from −10 s, (28, 0) from −8 s, (0, 0) from −6 s to the shot | T = 10.00 s (`card`), 8.00 s (`black_x2`), 6.00 s (`scoring_area`), 12.00 s (`episode`), each ± 0.01 s |
| MV17 | Sighter at (−10, 0); match shots S1 (0, 0) and S2 (2, 0) in series 1; match shot S3 (5, 0) in series 2 | 10a0 centre of S3: (2.333, 0) `mpi_session`, (5, 0) `mpi_series`, (1, 0) `mpi_causal`, own AAP `aap`; sighter centre (−10, 0) `mpi_session` |
| MV18 | Aim stationary at (1, 0) for 2 s; shot at (3, 0); group MPI (2, 0) | DA = 3.00 (`center_to_shot`), 2.00 (`aap_to_shot`), 1.00 (`mpi_to_shot`) |
| MV19 | Stationary at (0, 0) up to −400 ms, then 10 mm/s along x to the shot | S2 = 10.0 ± 0.2 (`s2_window_ms` 250), 8.0 ± 0.2 (500) |
| MV20 | MV3, window W[−1000, 0] (`metrics::window_metrics`, FR-MET-010) | mean distance 1.00 ± 0.01 mm; 100 % in 10.0; length 6.27 ± 0.06 mm; speed 6.27 ± 0.06 mm/s |
| MV21 | Linear motion from (0, 0) to (5, 0) at 10 mm/s, window W[−500, 0] | mean distance 2.50 ± 0.1 mm; 50 ± 2 % in 10.0; length 5.0 ± 0.1 mm; speed 10.0 ± 0.2 mm/s |

MV1 also gives: release_quality = 100, rel_v = 0, hold_sd = 0, hold_ratio = 100.
