use oosst_core::{score_shot, Target};
use wasm_bindgen::prelude::*;

#[cfg(feature = "crosscheck")]
pub mod crosscheck;
pub mod packed;
use packed::PackedTrace;

/// The cross-check digests that the build script computed natively from
/// `src/crosscheck.rs` (docs/20 M2, NFR-MAIN-006).
#[cfg(feature = "crosscheck")]
pub const NATIVE_CROSSCHECK: &str =
    include_str!(concat!(env!("OUT_DIR"), "/native_crosscheck.txt"));

/// The cross-check digests of this build, one `name=hex` per line. In a
/// wasm32 build they come from wasm32 code (`cargo xtask crosscheck`).
#[cfg(feature = "crosscheck")]
#[wasm_bindgen]
pub fn crosscheck_report() -> String {
    crosscheck::report(&crosscheck::run())
}

/// The digests that the build script computed natively.
#[cfg(feature = "crosscheck")]
#[wasm_bindgen]
pub fn crosscheck_native_report() -> String {
    NATIVE_CROSSCHECK.to_owned()
}

#[wasm_bindgen]
pub struct LiveTrace {
    inner: oosst_core::trace::LiveTrace,
    /// Target from `configure_target_json`, used by the live metrics.
    target: Option<Target>,
    /// Metric settings of the station (`set_metric_settings_json`); the
    /// control time comes from `set_control_ms`.
    metric_params: oosst_core::metrics::MetricParams,
    /// Target and display settings of `render_styled` (`set_style_json`).
    style: Option<(Target, oosst_core::display::DisplaySettings)>,
}

impl Default for LiveTrace {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl LiveTrace {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            inner: oosst_core::trace::LiveTrace::default(),
            target: None,
            metric_params: oosst_core::metrics::MetricParams::default(),
            style: None,
        }
    }

    pub fn reset(&mut self) {
        self.inner.reset();
    }
    pub fn load_recorded_json(&mut self, points_json: &str, shot_us: f64) -> Result<(), JsValue> {
        if !shot_us.is_finite() || shot_us < 0.0 {
            return Err(JsValue::from_str("Invalid shot time"));
        }
        let points: Vec<oosst_core::trace::TracePoint> = serde_json::from_str(points_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        self.inner
            .load_recorded(points, shot_us as i64)
            .map_err(JsValue::from_str)
    }
    /// Loads a recorded non-shot episode without a shot (FR-REP-005).
    pub fn load_episode_json(&mut self, points_json: &str) -> Result<(), JsValue> {
        let points: Vec<oosst_core::trace::TracePoint> = serde_json::from_str(points_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        self.inner
            .load_recorded_episode(points)
            .map_err(JsValue::from_str)
    }
    pub fn set_target_radius(&mut self, radius: f64) {
        self.inner.set_target_radius(radius);
    }
    pub fn configure_target_json(&mut self, target_json: &str) -> Result<(), JsValue> {
        let target: Target = serde_json::from_str(target_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        self.inner.configure_target(&target);
        self.target = Some(target);
        Ok(())
    }
    /// Sets the control interval C (ms) for the time colours and live
    /// metrics; validated against `metrics.control_time_ms`.
    pub fn set_control_ms(&mut self, control_ms: u32) -> Result<(), JsValue> {
        self.inner
            .set_control_ms(control_ms)
            .map_err(|e| JsValue::from_str(&e))
    }
    /// Sets the `metrics` and `trace` settings of the live metrics
    /// (FR-MET-002): the settings document of the station, or an object
    /// with these two groups. The control time does not change.
    pub fn set_metric_settings_json(&mut self, settings_json: &str) -> Result<(), JsValue> {
        self.metric_params = oosst_core::metrics::MetricParams::from_settings_json(settings_json)
            .map_err(|e| JsValue::from_str(&e))?;
        Ok(())
    }
    /// Control-window metrics of the current trace (`oosst_core::live`),
    /// `null` when the trace is empty or no target is configured. Pass the
    /// scored shot position when the trace's shot is known (NaN otherwise)
    /// and the absolute-ten centre for 10a0.
    pub fn live_metrics_json(
        &self,
        center_x: f64,
        center_y: f64,
        shot_x: f64,
        shot_y: f64,
    ) -> Result<String, JsValue> {
        let Some(target) = self.target.as_ref() else {
            return Ok("null".into());
        };
        let params = self
            .metric_params
            .with_control_ms((self.inner.control_us() / 1000) as u32)
            .map_err(|e| JsValue::from_str(&e))?;
        let shot_position = (shot_x.is_finite() && shot_y.is_finite()).then_some((shot_x, shot_y));
        let center = if center_x.is_finite() && center_y.is_finite() {
            (center_x, center_y)
        } else {
            (0.0, 0.0)
        };
        let metrics = oosst_core::live::live_metrics(
            &self.inner.points(),
            target,
            self.inner.shot_t_us().map(|t_us| (t_us, shot_position)),
            center,
            &params,
        );
        serde_json::to_string(&metrics).map_err(|error| JsValue::from_str(&error.to_string()))
    }
    /// Distance and smoothed speed series of the current trace relative to
    /// its shot (or newest sample): for each sample the time (s), the
    /// distance (mm), the speed (mm/s, NaN without a speed) and 1 for a path
    /// break before the sample.
    pub fn live_graph(&self) -> Vec<f64> {
        oosst_core::live::live_graph(&self.inner.points(), self.inner.shot_t_us())
            .into_iter()
            .flat_map(|point| {
                [
                    point.relative_s,
                    point.distance_mm,
                    point.speed_mm_s.unwrap_or(f64::NAN),
                    f64::from(u8::from(point.break_before)),
                ]
            })
            .collect()
    }
    /// Tracking quality over the newest `window_ms` of the live trace
    /// (FR-TRK-005; simulator and other traces without tracker counters),
    /// `null` with fewer than two connected samples.
    pub fn tracking_quality_json(&self, window_ms: u32) -> Result<String, JsValue> {
        serde_json::to_string(&oosst_core::live::trace_tracking_quality(
            &self.inner.points(),
            i64::from(window_ms) * 1000,
        ))
        .map_err(|error| JsValue::from_str(&error.to_string()))
    }
    /// Sample times (µs) of the current trace, for the ±1 sample replay
    /// steps (FR-REP-002).
    pub fn sample_times_json(&self) -> Result<String, JsValue> {
        let times: Vec<i64> = self.inner.points().iter().map(|point| point.t_us).collect();
        serde_json::to_string(&times).map_err(|error| JsValue::from_str(&error.to_string()))
    }
    pub fn set_outside_hold_ms(&mut self, milliseconds: u32) -> Result<(), JsValue> {
        self.inner
            .set_settings(oosst_core::trace::TraceSettings {
                outside_hold_ms: milliseconds,
            })
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn advance(&mut self, t_us: f64) {
        if t_us.is_finite() {
            self.inner.advance(t_us as i64);
        }
    }
    pub fn observe_absence(&mut self, t_us: f64) {
        if t_us.is_finite() {
            self.inner.observe_absence(t_us as i64);
        }
    }
    /// Applies a broadcast shot correction: samples at or after `from_us`
    /// (all when `from_us` is not finite) move by (dx, dy) (FR-CAL-014).
    pub fn translate_from(&mut self, dx_mm: f64, dy_mm: f64, from_us: f64) {
        self.inner
            .translate_from(dx_mm, dy_mm, from_us.is_finite().then_some(from_us as i64));
    }
    pub fn end_episode(&mut self) {
        self.inner.end_episode();
    }
    pub fn break_path(&mut self) {
        self.inner.break_path();
    }

    /// Removes a provisional sample reclassified as a spike (`aim.retract`,
    /// FR-DET-009). Returns whether it was drawn.
    pub fn retract_sample(&mut self, seq: f64) -> bool {
        seq.is_finite() && seq >= 0.0 && self.inner.retract(seq as u64)
    }

    pub fn push_sample(&mut self, x_mm: f64, y_mm: f64, t_us: f64, seq: f64) {
        if t_us.is_finite() && seq.is_finite() && t_us >= 0.0 && seq >= 0.0 {
            self.inner.push(x_mm, y_mm, t_us as i64, seq as u64);
        }
    }

    /// [`Self::push_sample`] with the live `aim` flags (docs/17 §3.5.1).
    /// The flag `INTERP_JOIN` draws the join to the previous sample dashed
    /// (FR-DET-010).
    pub fn push_sample_flags(&mut self, x_mm: f64, y_mm: f64, t_us: f64, seq: f64, flags: f64) {
        if t_us.is_finite() && seq.is_finite() && t_us >= 0.0 && seq >= 0.0 {
            let flags = if (0.0..=f64::from(u16::MAX)).contains(&flags) {
                flags as u16
            } else {
                0
            };
            self.inner
                .push_flagged(x_mm, y_mm, t_us as i64, seq as u64, flags);
        }
    }

    pub fn observe_shot(&mut self, t_us: f64) {
        if t_us.is_finite() && t_us >= 0.0 {
            self.inner.shot(t_us as i64);
        }
    }

    /// A shot in a rapid-fire window with shots left: the trace takes more
    /// shots up to `more_shots_until_us` (`shot.created`, FR-TRK-006).
    pub fn observe_shot_in_window(&mut self, t_us: f64, more_shots_until_us: f64) {
        if t_us.is_finite() && t_us >= 0.0 {
            let until = more_shots_until_us
                .is_finite()
                .then_some(more_shots_until_us as i64);
            self.inner.shot_in_window(t_us as i64, until);
        }
    }

    pub fn render_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.inner.render())
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    /// The state of the trace without its segments: the phase, the times and
    /// the counts. The views read it for each frame (NFR-PERF-015).
    pub fn state_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.inner.render_state())
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    /// The complete trace with the time colours of the preset.
    pub fn render_packed(&self) -> Result<PackedTrace, JsValue> {
        PackedTrace::new(self.inner.render()).map_err(|error| JsValue::from_str(&error))
    }

    /// Sets the target and the display settings of `render_styled`. A view
    /// calls it when one of them changes, not for each frame.
    pub fn set_style_json(
        &mut self,
        target_json: &str,
        settings_json: &str,
    ) -> Result<(), JsValue> {
        let target: Target = serde_json::from_str(target_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let settings: oosst_core::display::DisplaySettings = serde_json::from_str(settings_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        settings.validate().map_err(JsValue::from_str)?;
        self.style = Some((target, settings));
        Ok(())
    }

    /// The trace with the display settings of `set_style_json`, up to
    /// `playhead_us` (a negative number: the complete trace). The centre is
    /// the group centre of the group colours.
    pub fn render_styled(
        &self,
        center_x: f64,
        center_y: f64,
        playhead_us: f64,
    ) -> Result<PackedTrace, JsValue> {
        let (target, settings) = self
            .style
            .as_ref()
            .ok_or_else(|| JsValue::from_str("The trace has no display settings"))?;
        let playhead =
            (playhead_us.is_finite() && playhead_us >= 0.0).then_some(playhead_us as i64);
        let render = oosst_core::display::styled_trace(
            &self.inner,
            settings,
            target,
            (center_x, center_y),
            playhead,
        );
        PackedTrace::new(render).map_err(|error| JsValue::from_str(&error))
    }
}

/// The colour intervals of the preset "OOSST default" as a
/// `display.trace_colors` value: the start of a custom preset (FR-PAR-002).
/// `control_ms` is the control time C.
#[wasm_bindgen]
pub fn preset_trace_colors_json(control_ms: u32) -> Result<String, JsValue> {
    let model = oosst_core::time_colors::TimeColorModel::preset(i64::from(control_ms) * 1000);
    serde_json::to_string(&model.to_settings())
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

/// The colours of the colour-vision-safe palette (`display.palette`).
#[wasm_bindgen]
pub fn cvd_palette_json() -> String {
    serde_json::to_string(&oosst_core::time_colors::CVD_PALETTE).unwrap_or_default()
}

#[wasm_bindgen]
pub fn display_settings_json(input: &str) -> Result<String, JsValue> {
    let settings: oosst_core::display::DisplaySettings = if input.is_empty() {
        Default::default()
    } else {
        serde_json::from_str(input).map_err(|error| JsValue::from_str(&error.to_string()))?
    };
    settings.validate().map_err(JsValue::from_str)?;
    serde_json::to_string(&settings).map_err(|error| JsValue::from_str(&error.to_string()))
}

/// Reads the stored `oosst.v1.view.target.display` object (docs/13 §1.1).
/// A field that is not valid gives its schema default; the other fields
/// stay. Text that is not JSON gives all defaults.
#[wasm_bindgen]
pub fn stored_display_settings_json(stored: &str) -> Result<String, JsValue> {
    let value = serde_json::from_str(stored).unwrap_or(serde_json::Value::Null);
    serde_json::to_string(&oosst_core::display::DisplaySettings::from_stored(&value))
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

#[wasm_bindgen]
pub fn group_summary_json(shots_json: &str) -> Result<String, JsValue> {
    let shots: Vec<oosst_core::analysis::AnalysisShot> =
        serde_json::from_str(shots_json).map_err(|error| JsValue::from_str(&error.to_string()))?;
    serde_json::to_string(&oosst_core::analysis::group_analysis(&shots))
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

/// The live centre of 10a0 for each shot kind (FR-MET-002, docs/11 §2.2):
/// `{"match": [x, y], …}` in mm. `shots_json` lists the shots that count in
/// the statistics, with `x_mm`, `y_mm` and `kind`.
#[wasm_bindgen]
pub fn kind_centers_json(shots_json: &str) -> Result<String, JsValue> {
    use oosst_core::session::ShotKind;
    let error = |error: serde_json::Error| JsValue::from_str(&error.to_string());
    let shots: Vec<oosst_core::metrics::CenterShot> =
        serde_json::from_str(shots_json).map_err(error)?;
    let centers: std::collections::BTreeMap<ShotKind, (f64, f64)> = [
        ShotKind::Match,
        ShotKind::Practice,
        ShotKind::Sighter,
        ShotKind::Calibration,
    ]
    .into_iter()
    .map(|kind| (kind, oosst_core::metrics::kind_center(&shots, kind)))
    .collect();
    serde_json::to_string(&centers).map_err(error)
}

/// The core rule for totals and statistics (FR-SES-005, docs/12 §1): only
/// `valid` shots count. `status` is a docs/16 shot status, for example
/// `excluded`. An unknown status does not count.
#[wasm_bindgen]
pub fn shot_counts_in_statistics(status: &str) -> bool {
    serde_json::from_value::<oosst_core::session::ShotStatus>(serde_json::Value::from(status))
        .is_ok_and(oosst_core::session::ShotStatus::counts_in_statistics)
}

/// The core rule for the result of a session (FR-SCO-005): the kind of its
/// result shots, `match` else `practice`, from the JSON list `kinds_json`
/// of the kinds of its shots. `None` for a session with only sighters.
#[wasm_bindgen]
pub fn result_shot_kind(kinds_json: &str) -> Option<String> {
    let kinds: Vec<oosst_core::session::ShotKind> = serde_json::from_str(kinds_json).ok()?;
    let kind = oosst_core::session::ShotKind::of_result(kinds)?;
    serde_json::to_value(kind).ok()?.as_str().map(str::to_owned)
}

/// Whole-session statistics (FR-MET-005, FR-MET-007): `shots_json` is the
/// station's `Shot[]`, `metric_rows_json` the `rows` of a metric collection
/// (`[]` or empty when unavailable). `series_size` defaults to the core's
/// `DEFAULT_SERIES_SIZE` when omitted. `score_mode` is `decimal` (default)
/// or `integer`: then each shot counts its whole points (FR-SCO-010).
/// `trend_window` is `analysis.moving_average_window` (FR-MET-005), or the
/// default of the core.
#[wasm_bindgen]
pub fn session_statistics_json(
    shots_json: &str,
    metric_rows_json: &str,
    series_size: Option<u32>,
    score_mode: Option<String>,
    trend_window: Option<u32>,
) -> Result<String, JsValue> {
    let shots: Vec<oosst_core::session_stats::SessionShot> =
        serde_json::from_str(shots_json).map_err(|error| JsValue::from_str(&error.to_string()))?;
    let rows: Vec<oosst_core::session_stats::MetricRow> = if metric_rows_json.is_empty() {
        Vec::new()
    } else {
        serde_json::from_str(metric_rows_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?
    };
    let mut options = oosst_core::session_stats::SessionStatsOptions::default();
    if let Some(size) = series_size {
        options.series_size = size as usize;
    }
    if let Some(window) = trend_window {
        options.trend_window = window as usize;
    }
    options.score_mode = score_mode_of(score_mode).map_err(|error| JsValue::from_str(&error))?;
    let statistics = oosst_core::session_stats::session_statistics(&shots, &rows, &options)
        .map_err(|error| JsValue::from_str(&error))?;
    serde_json::to_string(&statistics).map_err(|error| JsValue::from_str(&error.to_string()))
}

/// The score mode of the client: `decimal` when it is absent.
fn score_mode_of(mode: Option<String>) -> Result<oosst_core::settings::ScoreMode, String> {
    mode.map_or(Ok(oosst_core::settings::ScoreMode::default()), |mode| {
        serde_json::from_value(mode.into()).map_err(|error| error.to_string())
    })
}

/// The core default series size (`DEFAULT_SERIES_SIZE`, A3). Statistics
/// use it for shots without the session actor's `series_index`.
#[wasm_bindgen]
pub fn default_series_size() -> u32 {
    oosst_core::session_stats::DEFAULT_SERIES_SIZE as u32
}

#[wasm_bindgen]
pub fn analysis_settings_json(input: &str) -> Result<String, JsValue> {
    let settings: oosst_core::metrics::AnalysisPreferences = if input.is_empty() {
        Default::default()
    } else {
        serde_json::from_str(input).map_err(|error| JsValue::from_str(&error.to_string()))?
    };
    settings.validate().map_err(|e| JsValue::from_str(&e))?;
    serde_json::to_string(&settings).map_err(|error| JsValue::from_str(&error.to_string()))
}

/// Correlation of two paired metric lists (FR-MET-006, docs/11 §5).
/// `xs_json` and `ys_json` are JSON arrays of numbers or `null`;
/// `min_n` is `analysis.min_n_correlation`. Returns `{ok: true, result}`
/// or `{ok: false, message}`.
#[wasm_bindgen]
pub fn correlation_json(xs_json: &str, ys_json: &str, min_n: u32) -> String {
    let parse = |text: &str| serde_json::from_str::<Vec<Option<f64>>>(text);
    let answer = match (parse(xs_json), parse(ys_json)) {
        (Ok(xs), Ok(ys)) if xs.len() == ys.len() => serde_json::json!({
            "ok": true,
            "result": oosst_core::metrics::correlation(&xs, &ys, min_n),
        }),
        (Ok(_), Ok(_)) => {
            serde_json::json!({"ok": false, "message": "The lists have different lengths"})
        }
        (Err(error), _) | (_, Err(error)) => {
            serde_json::json!({"ok": false, "message": error.to_string()})
        }
    };
    answer.to_string()
}

/// Metrics of a brushed time window of a recorded trace (FR-MET-010).
/// `points_json` is the trace points of the shot detail; the times are
/// absolute µs. `settings_json` is the `metric_settings` object of the
/// session (`metrics` and `trace`), so the path uses the same
/// `metrics.speed_smoothing_ms` as the stored metrics of the shot. An empty
/// text gives the schema defaults.
/// Returns `{ok: true, result}` or `{ok: false, message}`.
#[wasm_bindgen]
pub fn window_metrics_json(
    points_json: &str,
    target_json: &str,
    from_us: f64,
    to_us: f64,
    settings_json: &str,
) -> String {
    use oosst_core::metrics::MetricParams;
    let params = if settings_json.is_empty() {
        Ok(MetricParams::default())
    } else {
        MetricParams::from_settings_json(settings_json)
    };
    let parsed = serde_json::from_str::<Vec<oosst_core::trace::TracePoint>>(points_json)
        .map_err(|e| e.to_string())
        .and_then(|points| {
            serde_json::from_str::<oosst_core::Target>(target_json)
                .map(|target| (points, target))
                .map_err(|e| e.to_string())
        })
        .and_then(|(points, target)| params.map(|params| (points, target, params)));
    let answer = match parsed {
        Ok((points, target, params)) => serde_json::json!({
            "ok": true,
            "result": oosst_core::metrics::window_metrics(
                &points,
                &target,
                from_us as i64,
                to_us as i64,
                params.speed_smoothing_ms,
            ),
        }),
        Err(message) => serde_json::json!({"ok": false, "message": message}),
    };
    answer.to_string()
}

/// The trend of one metric versus the shot number (FR-MET-007).
/// `points_json` is `[[number, value | null], …]`; `window` is
/// `analysis.moving_average_window`. Returns `{ok: true, result}` or
/// `{ok: false, message}`.
#[wasm_bindgen]
pub fn metric_trend_json(points_json: &str, window: u32) -> String {
    let answer = match serde_json::from_str::<Vec<(u32, Option<f64>)>>(points_json) {
        Ok(points) => serde_json::json!({
            "ok": true,
            "result": oosst_core::session_stats::metric_trend(&points, window as usize),
        }),
        Err(error) => serde_json::json!({"ok": false, "message": error.to_string()}),
    };
    answer.to_string()
}

/// Histogram bins of the finite values (FR-REP-006). `values_json` is a
/// JSON array of numbers or `null`. Returns `{ok, result}` or `{ok, message}`.
#[wasm_bindgen]
pub fn histogram_json(values_json: &str, bins: u32) -> String {
    let answer = match serde_json::from_str::<Vec<Option<f64>>>(values_json) {
        Ok(values) => {
            let values: Vec<f64> = values.into_iter().flatten().collect();
            serde_json::json!({"ok": true, "result": oosst_core::metrics::histogram(&values, bins as usize)})
        }
        Err(error) => serde_json::json!({"ok": false, "message": error.to_string()}),
    };
    answer.to_string()
}

/// Mean y per x bucket of `width` (FR-REP-006). `pairs_json` is
/// `[[x, y], …]`. Returns `{ok, result}` or `{ok, message}`.
#[wasm_bindgen]
pub fn bucket_means_json(pairs_json: &str, width: f64) -> String {
    let answer = match serde_json::from_str::<Vec<(f64, f64)>>(pairs_json) {
        Ok(pairs) => {
            serde_json::json!({"ok": true, "result": oosst_core::metrics::bucket_means(&pairs, width)})
        }
        Err(error) => serde_json::json!({"ok": false, "message": error.to_string()}),
    };
    answer.to_string()
}

/// The scope curves and the mean shift curve of the scope graphs
/// (FR-PAR-005). `traces_json` is `[{shot_us, points}]`. Returns
/// `{ok: true, result: {curves, shift}}` or `{ok: false, message}`.
#[wasm_bindgen]
pub fn scope_curves_json(traces_json: &str, target_json: &str) -> String {
    let parsed = serde_json::from_str::<Vec<oosst_core::metrics::ScopeTrace>>(traces_json)
        .map_err(|e| e.to_string())
        .and_then(|traces| {
            serde_json::from_str::<Target>(target_json)
                .map(|target| (traces, target))
                .map_err(|e| e.to_string())
        });
    let answer = match parsed {
        Ok((traces, target)) => serde_json::json!({"ok": true, "result": {
            "curves": oosst_core::metrics::scope_curves(&traces, &target),
            "shift": oosst_core::metrics::mean_shift(&traces, &target),
        }}),
        Err(message) => serde_json::json!({"ok": false, "message": message}),
    };
    answer.to_string()
}

/// The Monte-Carlo probability estimate (FR-PAR-005). `shots_json` is
/// `[[x_mm, y_mm], …]`. Returns `{ok, result}` or `{ok, message}`.
#[wasm_bindgen]
pub fn probability_json(
    shots_json: &str,
    target_json: &str,
    sigma_mm: f64,
    samples: u32,
    seed: u32,
) -> String {
    let parsed = serde_json::from_str::<Vec<(f64, f64)>>(shots_json)
        .map_err(|e| e.to_string())
        .and_then(|shots| {
            serde_json::from_str::<Target>(target_json)
                .map(|target| (shots, target))
                .map_err(|e| e.to_string())
        });
    let answer = match parsed {
        Ok((shots, target)) => serde_json::json!({"ok": true, "result":
            oosst_core::metrics::probability(&shots, &target, sigma_mm, samples, u64::from(seed))}),
        Err(message) => serde_json::json!({"ok": false, "message": message}),
    };
    answer.to_string()
}

fn progress_answer(result: Result<serde_json::Value, String>) -> String {
    match result {
        Ok(value) => serde_json::json!({"ok": true, "result": value}),
        Err(message) => serde_json::json!({"ok": false, "message": message}),
    }
    .to_string()
}

/// Progress groups (FR-HIST-002). `points_json` is `[{date, value}]`;
/// `grouping` is `session`, `week` or `month`.
#[wasm_bindgen]
pub fn progress_json(points_json: &str, grouping: &str) -> String {
    progress_answer((|| {
        let points: Vec<oosst_core::progress::ProgressPoint> =
            serde_json::from_str(points_json).map_err(|e| e.to_string())?;
        let grouping: oosst_core::progress::Grouping =
            serde_json::from_value(serde_json::json!(grouping)).map_err(|e| e.to_string())?;
        Ok(serde_json::json!(oosst_core::progress::group(
            &points, grouping
        )))
    })())
}

/// Validates a target document with the core (FR-SCO-008, docs/07 §3) for
/// the target editor: `{ok: true, result: {name}}` or `{ok: false, message}`.
#[wasm_bindgen]
pub fn validate_target_json(target_json: &str) -> String {
    progress_answer(
        oosst_core::Target::load(target_json)
            .map(|target| serde_json::json!({ "name": target.name }))
            .map_err(|error| error.to_string()),
    )
}

fn csv_format(decimal_comma: bool) -> oosst_core::export::CsvFormat {
    if decimal_comma {
        oosst_core::export::CsvFormat::DecimalComma
    } else {
        oosst_core::export::CsvFormat::Standard
    }
}

/// Shots CSV of a session (FR-DATA-004, docs/16 §7). `input_json` is
/// `{session, shots}` of `oosst_core::export::ShotsExport`. `decimal_comma`
/// selects the form for a spreadsheet of a region with a decimal comma.
#[wasm_bindgen]
pub fn shots_csv_json(input_json: &str, decimal_comma: bool) -> String {
    progress_answer(
        serde_json::from_str::<oosst_core::export::ShotsExport>(input_json)
            .map(|input| {
                serde_json::json!(oosst_core::export::shots_csv(
                    &input,
                    csv_format(decimal_comma)
                ))
            })
            .map_err(|e| e.to_string()),
    )
}

/// Trace CSV of one or more shots (FR-DATA-004). `traces_json` is
/// `[{shot, t_us, points}]`. For `decimal_comma`, see [`shots_csv_json`].
#[wasm_bindgen]
pub fn trace_csv_json(traces_json: &str, decimal_comma: bool) -> String {
    progress_answer(
        serde_json::from_str::<Vec<oosst_core::export::ExportTrace>>(traces_json)
            .map(|traces| {
                serde_json::json!(oosst_core::export::trace_csv(
                    &traces,
                    csv_format(decimal_comma)
                ))
            })
            .map_err(|e| e.to_string()),
    )
}

/// Results CSV of the range hub (FR-HUB-012, docs/16 §7). `lines_json` is
/// a list of `oosst_core::export::ResultLine`. For `decimal_comma`, see
/// [`shots_csv_json`].
#[wasm_bindgen]
pub fn results_csv_json(lines_json: &str, decimal_comma: bool) -> String {
    progress_answer(
        serde_json::from_str::<Vec<oosst_core::export::ResultLine>>(lines_json)
            .map(|lines| {
                serde_json::json!(oosst_core::export::results_csv(
                    &lines,
                    csv_format(decimal_comma)
                ))
            })
            .map_err(|e| e.to_string()),
    )
}

/// JSON summary of a session (FR-DATA-004): `oosst.summary.v1`.
#[wasm_bindgen]
pub fn summary_json(input_json: &str) -> String {
    progress_answer(
        serde_json::from_str::<oosst_core::export::ShotsExport>(input_json)
            .map(|input| oosst_core::export::summary(&input))
            .map_err(|e| e.to_string()),
    )
}

/// Personal bests per discipline and preset (FR-HIST-003). `entries_json`
/// is the answer of `GET /api/v1/history/progress`. `score_mode` as in
/// `session_statistics_json`.
#[wasm_bindgen]
pub fn personal_bests_json(entries_json: &str, score_mode: Option<String>) -> String {
    progress_answer(score_mode_of(score_mode).and_then(|mode| {
        serde_json::from_str::<Vec<oosst_core::progress::ProgressEntry>>(entries_json)
            .map(|entries| serde_json::json!(oosst_core::progress::personal_bests(&entries, mode)))
            .map_err(|e| e.to_string())
    }))
}

/// The highlights of a session for the share image (FR-REP-010).
/// `input_json` is a `HighlightsInput`: the result shots, their metric rows
/// and the progress entries of the shooter. The result is `null` without a
/// shot.
#[wasm_bindgen]
pub fn session_highlights_json(input_json: &str) -> String {
    progress_answer(
        serde_json::from_str::<oosst_core::highlights::HighlightsInput>(input_json)
            .map(|input| serde_json::json!(oosst_core::highlights::session_highlights(&input)))
            .map_err(|e| e.to_string()),
    )
}

/// The comparisons of a session with international results for the share
/// image (FR-REP-011). `input_json` is a `ComparisonInput`.
#[wasm_bindgen]
pub fn session_comparisons_json(input_json: &str) -> String {
    progress_answer(
        serde_json::from_str::<oosst_core::comparison::ComparisonInput>(input_json)
            .map_err(|e| e.to_string())
            .and_then(|input| oosst_core::comparison::session_comparisons(&input))
            .map(|comparisons| serde_json::json!(comparisons)),
    )
}

/// Shots per day and the dry and live share (FR-HIST-004).
#[wasm_bindgen]
pub fn training_volume_json(entries_json: &str, today: &str, weeks: u32) -> String {
    progress_answer(
        serde_json::from_str::<Vec<oosst_core::progress::ProgressEntry>>(entries_json)
            .map(|entries| {
                serde_json::json!(oosst_core::progress::training_volume(
                    &entries, today, weeks
                ))
            })
            .map_err(|e| e.to_string()),
    )
}

#[wasm_bindgen]
pub fn metric_definitions_json() -> Result<String, JsValue> {
    serde_json::to_string(&oosst_core::metrics::definitions())
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

/// The default columns of the shot table (docs/11 §2, A3).
#[wasm_bindgen]
pub fn shot_table_columns_json() -> Result<String, JsValue> {
    serde_json::to_string(oosst_core::metrics::SHOT_TABLE_COLUMNS)
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

/// The default metric selection and the presets, keys in registry order
/// (FR-MET-011, docs/11 §2.6). The UI has no metric list of its own.
#[wasm_bindgen]
pub fn metric_presets_json() -> Result<String, JsValue> {
    serde_json::to_string(&oosst_core::metrics::metric_presets())
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

/// The stream-kind registry with channels, units, scales and semantic
/// tags (FR-EXT-001, docs/18 §1 X1).
#[wasm_bindgen]
pub fn stream_kinds_json() -> Result<String, JsValue> {
    serde_json::to_string(&oosst_core::stream::descriptors())
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

/// The values of a stored stream for a timeline lane (FR-SEN-010).
/// `chunks` is the answer of `GET /api/v1/sessions/{id}/streams/{sid}/chunks`
/// (docs/17 §4.6), `rate_hz` the rate of a uniform stream, and `meta_json`
/// the metadata of the stream. Gives `{"ok":true,"result":Series}` or
/// `{"ok":false,"message"}`.
#[wasm_bindgen]
pub fn stream_series_json(
    kind: &str,
    rate_hz: Option<f64>,
    meta_json: &str,
    chunks: &[u8],
    from_us: f64,
    to_us: f64,
    max_points: u32,
) -> String {
    use oosst_core::stream::{series, split_chunks, StreamKind};
    let read = || {
        let kind = StreamKind::from_id(kind).map_err(|error| error.to_string())?;
        let meta = serde_json::from_str(meta_json).map_err(|error| error.to_string())?;
        let chunks = split_chunks(chunks).map_err(|error| error.to_string())?;
        let range = (from_us as i64, to_us as i64);
        series(kind, rate_hz, &meta, chunks, range, max_points as usize)
            .map_err(|error| error.to_string())
    };
    match read() {
        Ok(result) => serde_json::json!({"ok": true, "result": result}).to_string(),
        Err(message) => serde_json::json!({"ok": false, "message": message}).to_string(),
    }
}

/// Preview of a last-shot correction (FR-CAL-011/014) for `shots_json`
/// (station shots without deleted shots, number order, with `run`, `kind`
/// and `series_index` for the series scope): Δ, first repositioned shot, the
/// large-correction warning and the corrected last-shot score. Uses the same
/// core planner as the station.
#[wasm_bindgen]
pub fn shot_correction_preview_json(
    target_json: &str,
    shots_json: &str,
    click_x_mm: f64,
    click_y_mm: f64,
    scope: &str,
) -> Result<String, JsValue> {
    use oosst_core::correction::{
        large_correction_limit_mm, plan_last_shot_correction, rescore, CorrectionScope,
        CorrectionShot,
    };
    let target: Target =
        serde_json::from_str(target_json).map_err(|error| JsValue::from_str(&error.to_string()))?;
    let shots: Vec<CorrectionShot> = serde_json::from_str(shots_json)
        .map_err(|error| JsValue::from_str(&format!("Invalid shot list: {error}")))?;
    let scope: CorrectionScope = serde_json::from_value(serde_json::Value::String(scope.into()))
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    let click = oosst_core::AimPosition {
        x_mm: click_x_mm,
        y_mm: click_y_mm,
    };
    let plan = plan_last_shot_correction(
        &target,
        oosst_core::AimPosition {
            x_mm: 0.0,
            y_mm: 0.0,
        },
        &shots,
        click,
        scope,
    )
    .map_err(|error| JsValue::from_str(&format!("{error:?}")))?;
    let score =
        rescore(&target, click).map_err(|error| JsValue::from_str(&format!("{error:?}")))?;
    serde_json::to_string(&serde_json::json!({
        "plan": plan,
        "score": score,
        "moved_shots": shots.iter().filter(|shot| plan.moves_shot(shot.t_us, shot.number)).count(),
        "large_limit_mm": large_correction_limit_mm(&target),
    }))
    .map_err(|error| JsValue::from_str(&error.to_string()))
}

/// The 10-ring and 9-ring reference distances of the live graphs
/// (FR-COACH-004): `[{score, distance_mm}]` with the scoring thresholds of
/// the core. A ring that the target does not define gives no entry.
#[wasm_bindgen]
pub fn ring_reference_json(target_json: &str, projectile_mm: f64) -> Result<String, JsValue> {
    let target: Target =
        serde_json::from_str(target_json).map_err(|error| JsValue::from_str(&error.to_string()))?;
    let lines: Vec<serde_json::Value> = [10, 9]
        .into_iter()
        .filter_map(|score| {
            oosst_core::ring_score_limit_mm(&target, score, projectile_mm)
                .map(|distance_mm| serde_json::json!({"score": score, "distance_mm": distance_mm}))
        })
        .collect();
    serde_json::to_string(&lines).map_err(|error| JsValue::from_str(&error.to_string()))
}

/// Shot direction (docs/11 `dir`, docs/10 §2) of a position relative to the
/// target centre: θ clockwise from 12 o'clock, the clock position and the
/// 8-way arrow (index 0 = up, clockwise) for the last-shot card and the D
/// column (FR-LIVE-003). `null` for a non-finite or centred position.
#[wasm_bindgen]
pub fn shot_direction_json(x_mm: f64, y_mm: f64) -> String {
    use oosst_core::geometry::{clock_position, direction_deg, Arrow8};
    if !x_mm.is_finite() || !y_mm.is_finite() || (x_mm == 0.0 && y_mm == 0.0) {
        return "null".into();
    }
    let theta = direction_deg(x_mm, y_mm);
    let arrow = Arrow8::from_direction_deg(theta);
    let arrow_index = match arrow {
        Arrow8::Up => 0,
        Arrow8::UpRight => 1,
        Arrow8::Right => 2,
        Arrow8::DownRight => 3,
        Arrow8::Down => 4,
        Arrow8::DownLeft => 5,
        Arrow8::Left => 6,
        Arrow8::UpLeft => 7,
    };
    serde_json::json!({
        "direction_deg": theta,
        "clock": clock_position(theta),
        "arrow": arrow.symbol().to_string(),
        "arrow_index": arrow_index,
    })
    .to_string()
}

/// Tracking quality from tracker counters (FR-TRK-005): valid samples over
/// processed frames in a window; `null` when nothing was processed.
#[wasm_bindgen]
pub fn tracking_quality_json(valid: f64, expected: f64) -> String {
    let count = |value: f64| (value.is_finite() && value >= 0.0).then_some(value as u64);
    match (count(valid), count(expected)) {
        (Some(valid), Some(expected)) => {
            serde_json::to_string(&oosst_core::live::tracking_quality(valid, expected))
                .unwrap_or_else(|_| "null".into())
        }
        _ => "null".into(),
    }
}

/// Parses and validates a preset with the core rules (FR-MOD-005, docs/12
/// §6). The result is the parsed preset, or the list of problems.
fn checked_preset(
    preset_json: &str,
) -> Result<oosst_core::session::Preset, Vec<serde_json::Value>> {
    use oosst_core::session::{Preset, PresetError};
    let problem = |path: Option<String>, message: String| serde_json::json!({ "path": path, "message": message });
    let preset: Preset = serde_json::from_str(preset_json).map_err(|error| {
        vec![problem(
            None,
            PresetError::Parse(error.to_string()).to_string(),
        )]
    })?;
    match preset.validate() {
        Ok(()) => Ok(preset),
        Err(PresetError::Invalid(problems)) => Err(problems
            .iter()
            .map(|p| problem(Some(p.path()), p.to_string()))
            .collect()),
        Err(error) => Err(vec![problem(None, error.to_string())]),
    }
}

/// The core validator of one setting for the settings forms (FR-SET-001,
/// A2). `key` is the dotted key, for example `kf.q`, and `value_json` is
/// the value as JSON. Returns a JSON array of the error texts; the array
/// is empty when the value is valid.
#[wasm_bindgen]
pub fn validate_setting_json(key: &str, value_json: &str) -> String {
    let errors = match serde_json::from_str::<serde_json::Value>(value_json) {
        Ok(value) => oosst_core::settings::Settings::validate_leaf(key, &value)
            .err()
            .map(|error| error.0)
            .unwrap_or_default(),
        Err(error) => vec![error.to_string()],
    };
    serde_json::to_string(&errors).unwrap_or_else(|_| "[]".to_owned())
}

/// The core preset validator for the preset editor (FR-MOD-005). Returns
/// `{"ok": bool, "problems": [{"path", "message"}]}`. `path` is the JSON
/// path of the field, for example `phases[0].windows.open_s`, or `null`
/// when the JSON does not parse.
#[wasm_bindgen]
pub fn validate_preset_json(preset_json: &str) -> String {
    let problems = checked_preset(preset_json).err().unwrap_or_default();
    serde_json::json!({ "ok": problems.is_empty(), "problems": problems }).to_string()
}

/// The timeline preview of a preset, calculated by the core from the
/// engine schedule builder (FR-MOD-005, docs/12 §6). Returns
/// `{"ok": true, "problems": [], "timeline": {...}}`, or `ok` false with
/// the problems of `validate_preset_json` and `timeline` null.
/// `session_target_id` is the target of the New session dialog.
#[wasm_bindgen]
pub fn preset_timeline_json(preset_json: &str, session_target_id: &str) -> String {
    match checked_preset(preset_json) {
        Ok(preset) => serde_json::json!({
            "ok": true,
            "problems": [],
            "timeline": oosst_core::session::preset_timeline(&preset, session_target_id),
        }),
        Err(problems) => serde_json::json!({ "ok": false, "problems": problems, "timeline": null }),
    }
    .to_string()
}

/// The answer of a tool function: `{"ok": true, "result": {...}}`, or
/// `{"ok": false, "field": "<input field or null>", "message": "..."}`.
/// `field` is null when the input JSON does not parse.
fn tool_answer(
    answer: Result<
        Result<serde_json::Value, oosst_core::geometry::ToolInputError>,
        serde_json::Error,
    >,
) -> String {
    match answer {
        Err(error) => {
            serde_json::json!({ "ok": false, "field": null, "message": error.to_string() })
        }
        Ok(Ok(result)) => serde_json::json!({ "ok": true, "result": result }),
        Ok(Err(error)) => serde_json::json!({
            "ok": false,
            "field": error.field,
            "message": error.to_string(),
        }),
    }
    .to_string()
}

/// The Reduced distance tool (FR-TOOL-002, FR-TOOL-003, docs/10 §7). The
/// input is `ReducedDistanceInput` as JSON, in mm.
#[wasm_bindgen]
pub fn reduced_distance_json(input_json: &str) -> String {
    tool_answer(
        serde_json::from_str::<oosst_core::geometry::ReducedDistanceInput>(input_json).map(
            |input| {
                oosst_core::geometry::reduced_distance(&input)
                    .map(|result| serde_json::to_value(result).unwrap_or_default())
            },
        ),
    )
}

/// The lens calculator (FR-TOOL-004, docs/06 §3). The input is `LensInput`
/// as JSON; `given` is `{"black_px": n}` or `{"focal_mm": n}`.
#[wasm_bindgen]
pub fn lens_json(input_json: &str) -> String {
    tool_answer(
        serde_json::from_str::<oosst_core::geometry::LensInput>(input_json).map(|input| {
            oosst_core::geometry::lens(&input)
                .map(|result| serde_json::to_value(result).unwrap_or_default())
        }),
    )
}

/// The lens comparison (FR-TOOL-006). The input is `LensTableInput` as JSON.
#[wasm_bindgen]
pub fn lens_table_json(input_json: &str) -> String {
    tool_answer(
        serde_json::from_str::<oosst_core::geometry::LensTableInput>(input_json).map(|input| {
            oosst_core::geometry::lens_table(&input)
                .map(|result| serde_json::to_value(result).unwrap_or_default())
        }),
    )
}

/// The practice distance of an existing card (FR-TOOL-007). The input is
/// `CardDistanceInput` as JSON.
#[wasm_bindgen]
pub fn card_distance_json(input_json: &str) -> String {
    tool_answer(
        serde_json::from_str::<oosst_core::geometry::CardDistanceInput>(input_json).map(|input| {
            oosst_core::geometry::card_distance(&input)
                .map(|result| serde_json::to_value(result).unwrap_or_default())
        }),
    )
}

/// The clicks of the sight (FR-TOOL-008). The input is `SightInput` as JSON.
#[wasm_bindgen]
pub fn sight_clicks_json(input_json: &str) -> String {
    tool_answer(
        serde_json::from_str::<oosst_core::geometry::SightInput>(input_json).map(|input| {
            oosst_core::geometry::sight_clicks(&input)
                .map(|result| serde_json::to_value(result).unwrap_or_default())
        }),
    )
}

/// The ranking of several sessions (FR-HUB-009, docs/12 §7a). The input is
/// `RankInput` as JSON: `by` is `integer` or `decimal`, and each entry
/// has `id`, `kind` and the `shots` of the session snapshot.
#[wasm_bindgen]
pub fn rank_sessions_json(input_json: &str) -> Result<String, JsValue> {
    let input: oosst_core::session::RankInput =
        serde_json::from_str(input_json).map_err(|error| JsValue::from_str(&error.to_string()))?;
    serde_json::to_string(&oosst_core::session::rank(&input.entries, input.by))
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

/// The page layout of the target print tool (FR-TOOL-001, docs/13 §9).
/// The input is `PrintLayoutInput` as JSON; `paper` is `"a4"`, `"a3"`,
/// `"letter"` or `{"custom": {"width_mm": w, "height_mm": h}}`.
#[wasm_bindgen]
pub fn print_layout_json(input_json: &str) -> String {
    tool_answer(
        serde_json::from_str::<oosst_core::geometry::PrintLayoutInput>(input_json).map(|input| {
            oosst_core::geometry::print_layout(&input)
                .map(|result| serde_json::to_value(result).unwrap_or_default())
        }),
    )
}

/// The fire mode of a live shot with the gun type `gun_type` (FR-PRO-002,
/// FR-SHOT-015, docs/21 Q-SHOT-10): `air` or `cartridge`. An unknown gun
/// type gives the fire mode without a profile, `air`.
#[wasm_bindgen]
pub fn live_fire_mode(gun_type: &str) -> String {
    use oosst_core::audio::GunType;
    let gun = serde_json::from_value::<GunType>(serde_json::Value::from(gun_type)).ok();
    serde_json::to_value(GunType::live_fire_mode_of(gun))
        .ok()
        .and_then(|mode| mode.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// A value in % of the image width in px for a frame `width` px wide, for
/// the px hint of a settings field (FR-DET-001, FR-DET-002, FR-DET-008).
#[wasm_bindgen]
pub fn pct_of_width(pct: f64, width: u32) -> f64 {
    oosst_core::settings::pct_of_width(pct, width)
}

/// A value in px as % of the image width of a frame `width` px wide, for an
/// input in px (FR-DET-017).
#[wasm_bindgen]
pub fn width_pct_of_px(px: f64, width: u32) -> f64 {
    oosst_core::settings::width_pct_of_px(px, width)
}

#[wasm_bindgen]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

#[wasm_bindgen]
pub fn score_json(
    target_json: &str,
    x_mm: f64,
    y_mm: f64,
    projectile_mm: f64,
) -> Result<String, JsValue> {
    let target: Target =
        serde_json::from_str(target_json).map_err(|error| JsValue::from_str(&error.to_string()))?;
    let score = score_shot(&target, x_mm, y_mm, projectile_mm)
        .map_err(|error| JsValue::from_str(&format!("Scoring failed: {error:?}")))?;
    serde_json::to_string(&score).map_err(|error| JsValue::from_str(&error.to_string()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn fr_det_008_pct_of_width_gives_px_of_the_frame() {
        assert!((super::pct_of_width(0.5, 1280) - 6.4).abs() < 1e-12);
        assert!((super::pct_of_width(0.5, 640) - 3.2).abs() < 1e-12);
    }

    #[test]
    fn fr_det_017_width_pct_of_px_is_the_inverse() {
        assert!((super::width_pct_of_px(6.4, 1280) - 0.5).abs() < 1e-12);
        assert!(
            (super::pct_of_width(super::width_pct_of_px(85.0, 1920), 1920) - 85.0).abs() < 1e-9
        );
        assert_eq!(super::width_pct_of_px(85.0, 0), 0.0);
    }

    #[test]
    fn fr_pro_002_gun_type_gives_the_live_fire_mode() {
        assert_eq!(super::live_fire_mode("air_rifle"), "air");
        assert_eq!(super::live_fire_mode("other"), "air");
        assert_eq!(super::live_fire_mode("pistol_22"), "cartridge");
        assert_eq!(super::live_fire_mode("pistol_cf"), "cartridge");
        assert_eq!(super::live_fire_mode("unknown"), "air");
    }

    #[test]
    fn fr_hist_002_wasm_progress_exports() {
        let groups: serde_json::Value = serde_json::from_str(&super::progress_json(
            r#"[{"date":"2026-11-02","value":9.8},{"date":"2026-11-04","value":10.2}]"#,
            "week",
        ))
        .expect("JSON");
        assert_eq!(groups["result"][0]["n"], 2);
        let entries = r#"[{"id":"a","date":"2026-11-02","shots":60,"total_tenths":5751,"series_tenths":[960],"complete":true,"fire_mode":"dry"}]"#;
        let bests: serde_json::Value =
            serde_json::from_str(&super::personal_bests_json(entries, None)).expect("JSON");
        assert_eq!(bests["result"][0]["best_total"]["tenths"], 5751.0);
        let volume: serde_json::Value =
            serde_json::from_str(&super::training_volume_json(entries, "2026-11-20", 26))
                .expect("JSON");
        assert_eq!(volume["result"]["days"][0]["shots"], 60);
        let bad: serde_json::Value =
            serde_json::from_str(&super::progress_json("[]", "year")).expect("JSON");
        assert_eq!(bad["ok"], false);
    }
    #[test]
    fn fr_par_005_wasm_scope_curves_and_probability() {
        let target = include_str!("../../../data/targets/issf_10m_air_rifle.json");
        let points: Vec<serde_json::Value> = (0..=300)
            .map(|i| serde_json::json!({"x_mm": 1.0, "y_mm": 0.0, "t_us": i * 10_000, "seq": i, "break_before": i == 0}))
            .collect();
        let traces = serde_json::json!([{ "shot_us": 2_500_000, "points": points }]).to_string();
        let answer: serde_json::Value =
            serde_json::from_str(&super::scope_curves_json(&traces, target)).expect("JSON");
        assert_eq!(answer["ok"], true);
        assert_eq!(answer["result"]["curves"]["n"][0], 1);
        assert_eq!(answer["result"]["curves"]["r_mm"][0], 1.0);
        assert!(answer["result"]["shift"]["mean_tenths"].is_array());
        let p: serde_json::Value =
            serde_json::from_str(&super::probability_json("[[0, 0]]", target, 0.0, 100, 1))
                .expect("JSON");
        assert_eq!(p["result"]["expected_total"], 10.0);
        let bad: serde_json::Value =
            serde_json::from_str(&super::scope_curves_json("x", target)).expect("JSON");
        assert_eq!(bad["ok"], false);
    }
    #[test]
    fn fr_rep_006_wasm_histogram_and_buckets() {
        let bins: serde_json::Value =
            serde_json::from_str(&super::histogram_json("[1, 2, 2, 3, 9, null]", 4)).expect("JSON");
        assert_eq!(bins["ok"], true);
        assert_eq!(bins["result"][0]["count"], 3);
        let buckets: serde_json::Value =
            serde_json::from_str(&super::bucket_means_json("[[3, 100], [3.5, 90]]", 2.0))
                .expect("JSON");
        assert_eq!(buckets["result"][0]["mean"], 95.0);
        let bad: serde_json::Value =
            serde_json::from_str(&super::histogram_json("x", 4)).expect("JSON");
        assert_eq!(bad["ok"], false);
    }
    #[test]
    fn fr_met_011_wasm_metric_presets_json_gives_the_core_sets() {
        let answer: serde_json::Value =
            serde_json::from_str(&super::metric_presets_json().expect("JSON")).expect("JSON");
        assert_eq!(
            answer,
            serde_json::to_value(oosst_core::metrics::metric_presets()).expect("JSON")
        );
        assert_eq!(answer[0]["id"], "default");
        assert_eq!(answer[2]["id"], "shot_release");
        assert_eq!(answer[3]["keys"][0], "da_mm");
    }
    #[test]
    fn fr_met_007_wasm_metric_trend() {
        let answer: serde_json::Value = serde_json::from_str(&super::metric_trend_json(
            r#"[[1, 10], [2, null], [3, 14]]"#,
            5,
        ))
        .expect("JSON");
        assert_eq!(answer["ok"], true);
        assert_eq!(answer["result"]["points"].as_array().map(Vec::len), Some(2));
        assert_eq!(answer["result"]["points"][1]["moving_avg"], 12.0);
        let bad: serde_json::Value =
            serde_json::from_str(&super::metric_trend_json("x", 5)).expect("JSON");
        assert_eq!(bad["ok"], false);
    }
    #[test]
    fn fr_rep_005_wasm_loads_an_episode_without_a_shot() {
        let points: Vec<serde_json::Value> = (0..20)
            .map(|i| serde_json::json!({"x_mm": 0.0, "y_mm": 0.0, "t_us": i * 10_000, "seq": i + 1, "break_before": i == 0}))
            .collect();
        let mut trace = super::LiveTrace::new();
        trace
            .load_episode_json(&serde_json::to_string(&points).expect("points"))
            .expect("episode");
        assert_eq!(trace.inner.shot_t_us(), None);
        assert_eq!(trace.inner.points().len(), 20);
    }
    #[test]
    fn fr_met_010_wasm_window_metrics() {
        let points: Vec<serde_json::Value> = (0..=200)
            .map(|i| serde_json::json!({"x_mm": 0.0, "y_mm": 0.0, "t_us": i * 10_000, "seq": i, "break_before": i == 0}))
            .collect();
        let target = include_str!("../../../data/targets/issf_10m_air_rifle.json");
        let answer: serde_json::Value = serde_json::from_str(&super::window_metrics_json(
            &serde_json::to_string(&points).expect("points"),
            target,
            1_000_000.0,
            2_000_000.0,
            "",
        ))
        .expect("JSON");
        assert_eq!(answer["ok"], true);
        assert_eq!(answer["result"]["mean_distance_mm"], 0.0);
        assert_eq!(answer["result"]["p10_pct"], 100.0);
        let bad: serde_json::Value =
            serde_json::from_str(&super::window_metrics_json("x", target, 0.0, 1.0, ""))
                .expect("JSON");
        assert_eq!(bad["ok"], false);
    }
    /// The window uses the smoothing of the session, as the stored metrics do.
    #[test]
    fn fr_met_010_window_metrics_use_the_settings_of_the_session() {
        // A circle of radius 1 mm with a period of 1 s, 100 samples per second.
        let points: Vec<serde_json::Value> = (0..=200)
            .map(|i| {
                let angle = f64::from(i) / 100.0 * std::f64::consts::TAU;
                serde_json::json!({"x_mm": libm::cos(angle), "y_mm": libm::sin(angle),
                    "t_us": i * 10_000, "seq": i, "break_before": i == 0})
            })
            .collect();
        let points = serde_json::to_string(&points).expect("points");
        let target = include_str!("../../../data/targets/issf_10m_air_rifle.json");
        let length = |settings: &str| {
            let answer: serde_json::Value = serde_json::from_str(&super::window_metrics_json(
                &points,
                target,
                500_000.0,
                1_500_000.0,
                settings,
            ))
            .expect("JSON");
            answer["result"]["length_mm"].as_f64().expect("length")
        };
        let raw = length(r#"{"metrics":{"speed_smoothing_ms":0},"trace":{}}"#);
        let smooth = length(r#"{"metrics":{"speed_smoothing_ms":100},"trace":{}}"#);
        assert!((raw - std::f64::consts::TAU).abs() < 0.02, "{raw}");
        assert!(smooth < raw - 0.05, "{smooth} is not less than {raw}");
        let default = length("");
        assert_eq!(default, length(r#"{"metrics":{},"trace":{}}"#));
    }
    #[test]
    fn fr_met_006_wasm_correlation_matches_the_core() {
        let answer: serde_json::Value =
            serde_json::from_str(&super::correlation_json("[1,2,3,4,5]", "[2,4,5,4,5]", 5))
                .expect("JSON");
        assert_eq!(answer["ok"], true);
        assert_eq!(answer["result"]["n"], 5);
        assert!((answer["result"]["r"].as_f64().expect("r") - 0.7746).abs() < 1e-4);
        assert!((answer["result"]["p_value"].as_f64().expect("p") - 0.124).abs() < 1e-3);
        let short: serde_json::Value =
            serde_json::from_str(&super::correlation_json("[1,null]", "[2,3]", 5)).expect("JSON");
        assert_eq!(short["result"]["n"], 1);
        assert!(short["result"]["r"].is_null());
        let bad: serde_json::Value =
            serde_json::from_str(&super::correlation_json("[1]", "[1,2]", 5)).expect("JSON");
        assert_eq!(bad["ok"], false);
    }
    #[test]
    fn fr_set_001_validate_setting_uses_the_schema_rules() {
        let errors = |key: &str, value: &str| -> Vec<String> {
            serde_json::from_str(&super::validate_setting_json(key, value)).expect("JSON")
        };
        assert!(errors("kf.q", "50").is_empty());
        assert!(errors("d1.k_close", "\"auto\"").is_empty());
        assert!(errors("session.out_of_window_policy", "null").is_empty());
        assert_eq!(errors("kf.q", "0").len(), 1);
        // `x-odd`: a kernel size must be odd.
        assert_eq!(errors("d1.k_open", "4").len(), 1);
        assert_eq!(errors("coach.quick_tags", r#"["a","a"]"#).len(), 1);
        assert_eq!(errors("no.such_key", "1").len(), 1);
        assert_eq!(errors("kf.q", "not json").len(), 1);
    }
    #[test]
    fn fr_tool_003_wasm_reduced_distance_and_field_error() {
        let input = r#"{"nominal_distance_mm":10000,"centre_height_mm":1400,"practice_distance_mm":5000,"eye_offset_mm":700,"eye_height_mm":1600,"card_width_mm":170,"card_height_mm":170,"black_diameter_mm":59.5,"ten_ring_diameter_mm":11.5}"#;
        let answer: serde_json::Value =
            serde_json::from_str(&super::reduced_distance_json(input)).expect("JSON");
        assert_eq!(answer["ok"], true);
        let k = answer["result"]["k"].as_f64().expect("k");
        assert!((k - 5_700.0 / 10_700.0).abs() < 1e-12);
        assert_eq!(answer["result"]["max_single_sheet_mm"]["a4"], 10_000.0);
        let too_far = input.replace(
            "\"practice_distance_mm\":5000",
            "\"practice_distance_mm\":12000",
        );
        let answer: serde_json::Value =
            serde_json::from_str(&super::reduced_distance_json(&too_far)).expect("JSON");
        assert_eq!(answer["ok"], false);
        assert_eq!(answer["field"], "practice_distance_mm");
        let answer: serde_json::Value =
            serde_json::from_str(&super::reduced_distance_json("{}")).expect("JSON");
        assert_eq!(
            (answer["ok"].clone(), answer["field"].clone()),
            (false.into(), serde_json::Value::Null)
        );
    }
    #[test]
    fn fr_tool_004_wasm_lens_both_directions() {
        let lens = |given: &str| -> serde_json::Value {
            let input = format!(
                r#"{{"nominal_distance_mm":10000,"practice_distance_mm":5000,"eye_offset_mm":700,"pixel_pitch_um":3.0,"width_px":640,"black_diameter_mm":59.5,"given":{given}}}"#
            );
            serde_json::from_str(&super::lens_json(&input)).expect("JSON")
        };
        let answer = lens(r#"{"black_px":100}"#);
        assert_eq!(answer["ok"], true);
        let focal = answer["result"]["focal_mm"].as_f64().expect("focal");
        assert!((focal - 47.324_192_835).abs() < 1e-6, "{focal}");
        assert_eq!(answer["result"]["black_px_range"], "recommended");
        let answer = lens(r#"{"focal_mm":50}"#);
        let px = answer["result"]["black_px"].as_f64().expect("px");
        assert!((px - 105.654_205_6).abs() < 1e-6, "{px}");
        let answer = lens(r#"{"focal_mm":0}"#);
        assert_eq!(answer["field"], "focal_mm");
    }
    #[test]
    fn fr_tool_001_wasm_print_layout() {
        let layout = |input: &str| -> serde_json::Value {
            serde_json::from_str(&super::print_layout_json(input)).expect("JSON")
        };
        let answer = layout(
            r#"{"card_width_mm":550,"card_height_mm":550,"k":1,"ruler_measured_mm":100,"paper":"a4","copies":"one"}"#,
        );
        assert_eq!(answer["ok"], true);
        assert_eq!(answer["result"]["landscape"], true);
        assert_eq!(answer["result"]["sheets"].as_array().map(Vec::len), Some(8));
        let answer = layout(
            r#"{"card_width_mm":170,"card_height_mm":170,"k":0.5,"ruler_measured_mm":100,"paper":{"custom":{"width_mm":40,"height_mm":40}},"copies":"fill"}"#,
        );
        assert_eq!(
            (answer["ok"].clone(), answer["field"].clone()),
            (false.into(), "paper".into())
        );
    }
    #[test]
    fn fr_rep_002_recorded_shot_uses_shared_time_colors_and_replay() {
        let mut trace = super::LiveTrace::new();
        let points = r#"[{"x_mm":0,"y_mm":0,"t_us":0,"seq":1,"break_before":true},{"x_mm":10,"y_mm":0,"t_us":100000,"seq":2,"break_before":false}]"#;
        trace.load_recorded_json(points, 50_000.0).expect("load");
        let render: serde_json::Value =
            serde_json::from_str(&trace.render_json().expect("render")).expect("JSON");
        assert_eq!(render["points"], 2);
        assert_eq!(render["finished"], true);
        trace
            .set_style_json(
                include_str!("../../../data/targets/issf_10m_air_pistol.json"),
                &super::display_settings_json("").expect("settings"),
            )
            .expect("style");
        let replay = trace.render_styled(0.0, 0.0, 50_000.0).expect("replay");
        let replay: serde_json::Value = serde_json::from_str(&replay.state_json()).expect("JSON");
        assert_eq!(replay["head"]["x_mm"], 5.0);
    }
    #[test]
    fn fr_live_002_wasm_preserves_trace_timing_colors_and_reset() {
        let mut trace = super::LiveTrace::new();
        trace.push_sample(0.0, 0.0, 0.0, 1.0);
        trace.push_sample(1.0, 0.0, 33_333.0, 2.0);
        trace.observe_shot(33_333.0);
        let render: serde_json::Value =
            serde_json::from_str(&trace.render_json().expect("render")).expect("JSON");
        assert_eq!(render["shot_t_us"], 33_333);
        assert_eq!(render["head_color"], "#ed3939");
        trace.end_episode();
        trace.observe_absence(50_000.0);
        trace.push_sample(2.0, 0.0, 1_550_000.0, 3.0);
        let render: serde_json::Value =
            serde_json::from_str(&trace.render_json().expect("render")).expect("JSON");
        assert_eq!(render["points"], 1);
        assert_eq!(render["shot_t_us"], serde_json::Value::Null);
    }
    #[test]
    fn fr_met_001_wasm_live_metrics_freeze_at_the_shot() {
        let mut trace = super::LiveTrace::new();
        assert_eq!(
            trace
                .live_metrics_json(0.0, 0.0, f64::NAN, f64::NAN)
                .expect("json"),
            "null"
        );
        let target = include_str!("../../../data/targets/issf_10m_air_pistol.json");
        trace.configure_target_json(target).expect("target");
        trace.set_control_ms(500).expect("control");
        for index in 0..=100 {
            trace.push_sample(
                2.0,
                0.0,
                f64::from(index) * 10_000.0,
                f64::from(index) + 1.0,
            );
        }
        let live: serde_json::Value = serde_json::from_str(
            &trace
                .live_metrics_json(0.0, 0.0, f64::NAN, f64::NAN)
                .expect("json"),
        )
        .expect("JSON");
        assert_eq!(live["window_start_us"], 500_000);
        assert_eq!(live["aap_dev_mm"], serde_json::Value::Null);
        trace.observe_shot(1_000_000.0);
        let live: serde_json::Value =
            serde_json::from_str(&trace.live_metrics_json(0.0, 0.0, 5.0, 4.0).expect("json"))
                .expect("JSON");
        assert_eq!(live["at_shot"], true);
        assert_eq!(live["aap_dev_mm"], 5.0);
        let graph = trace.live_graph();
        assert_eq!(graph.len(), 101 * 4);
        assert_eq!(graph[..4], [-1.0, 2.0, 0.0, 1.0]);
        assert_eq!(graph[400..], [0.0, 2.0, 0.0, 0.0]);
    }

    #[test]
    fn fr_met_005_wasm_session_statistics_accepts_station_shots() {
        let shots = r#"[{"number":1,"t_us":0,"x_mm":0,"y_mm":0,"score_int":10,"score_tenths":109,"inner_ten":true,"timing_approx":false},
            {"number":2,"t_us":5000000,"x_mm":3,"y_mm":0,"score_int":9,"score_tenths":95,"inner_ten":false}]"#;
        let rows = r#"[{"number":2,"metrics":{"aiming_time_s":4.5,"low_coverage":false}}]"#;
        let stats: serde_json::Value = serde_json::from_str(
            &super::session_statistics_json(shots, rows, Some(10), None, None).expect("stats"),
        )
        .expect("JSON");
        assert_eq!(stats["total_tenths"], 204);
        assert_eq!(stats["series"][0]["total_tenths"], 204);
        assert_eq!(stats["metrics"][0]["key"], "aiming_time_s");
        assert_eq!(stats["timing"]["duration_s"], 5.0);
        assert!(super::session_statistics_json(shots, "", None, None, None).is_ok());
        // The window of the trend is `analysis.moving_average_window`.
        let trend = |window| -> serde_json::Value {
            let text = super::session_statistics_json(shots, "", None, None, window);
            serde_json::from_str(&text.expect("stats")).expect("JSON")
        };
        assert_eq!(trend(None)["trend"]["window"], 5);
        assert_eq!(trend(Some(2))["trend"]["window"], 2);
    }

    #[test]
    fn fr_ses_005_wasm_status_rule_is_the_core_rule() {
        assert!(super::shot_counts_in_statistics("valid"));
        for status in ["excluded", "deleted", "unscored", "unknown"] {
            assert!(!super::shot_counts_in_statistics(status), "{status}");
        }
    }

    #[test]
    fn fr_ses_007_wasm_statistics_follow_the_series_index() {
        // Record 2 was deleted; records 1 and 3 are series 1 and 2.
        let shots = r#"[{"number":1,"x_mm":0,"y_mm":0,"score_int":10,"score_tenths":100,"inner_ten":false,"kind":"practice","run":0,"series_index":1},
            {"number":3,"x_mm":0,"y_mm":0,"score_int":9,"score_tenths":90,"inner_ten":false,"kind":"practice","run":0,"series_index":2}]"#;
        let stats: serde_json::Value = serde_json::from_str(
            &super::session_statistics_json(shots, "", None, None, None).expect("stats"),
        )
        .expect("JSON");
        assert_eq!(stats["series"][1]["first_shot"], 3);
        assert_eq!(stats["series_size"], super::default_series_size());
        assert_eq!(super::default_series_size(), 10);
    }
    #[test]
    fn fr_cal_011_wasm_correction_preview_matches_the_core_planner() {
        let target = include_str!("../../../data/targets/issf_10m_air_pistol.json");
        let shots = r#"[{"number":1,"episode_start_us":0,"t_us":4000000,"x_mm":3,"y_mm":-1},
            {"number":2,"episode_start_us":10000000,"t_us":14000000,"x_mm":3,"y_mm":-1}]"#;
        let preview: serde_json::Value = serde_json::from_str(
            &super::shot_correction_preview_json(target, shots, 0.0, 0.0, "from_shot")
                .expect("preview"),
        )
        .expect("JSON");
        assert_eq!(preview["plan"]["dx_mm"], -3.0);
        assert_eq!(preview["plan"]["from_us"], 10_000_000);
        assert_eq!(preview["moved_shots"], 1);
        assert_eq!(preview["score"]["score_tenths"], 109);
        assert_eq!(preview["plan"]["large"], false);
        let session: serde_json::Value = serde_json::from_str(
            &super::shot_correction_preview_json(target, shots, 0.0, 0.0, "session")
                .expect("preview"),
        )
        .expect("JSON");
        assert_eq!(session["moved_shots"], 2);
        // The series scope uses the station's run, kind and series_index.
        let series_shots = r#"[{"number":1,"x_mm":3,"y_mm":-1,"run":0,"kind":"match","series_index":1},
            {"number":2,"episode_start_us":10000000,"x_mm":3,"y_mm":-1,"run":0,"kind":"match","series_index":1},
            {"number":4,"episode_start_us":30000000,"x_mm":3,"y_mm":-1,"run":0,"kind":"match","series_index":2}]"#;
        let series: serde_json::Value = serde_json::from_str(
            &super::shot_correction_preview_json(target, series_shots, 0.0, 0.0, "series")
                .expect("preview"),
        )
        .expect("JSON");
        assert_eq!(series["plan"]["first_shot"], 4);
        assert_eq!(series["moved_shots"], 1);
        let mut trace = super::LiveTrace::new();
        trace.push_sample(3.0, -1.0, 0.0, 1.0);
        trace.translate_from(-3.0, 1.0, f64::NAN);
        let render: serde_json::Value =
            serde_json::from_str(&trace.render_json().expect("render")).expect("JSON");
        assert_eq!(render["head"]["x_mm"], 0.0);
    }
    #[test]
    fn fr_live_003_wasm_shot_direction_uses_core_geometry() {
        let right: serde_json::Value =
            serde_json::from_str(&super::shot_direction_json(3.0, 0.0)).expect("JSON");
        assert_eq!(right["direction_deg"], 90.0);
        assert_eq!(right["clock"], 3);
        assert_eq!(right["arrow"], "→");
        assert_eq!(right["arrow_index"], 2);
        let low_left: serde_json::Value =
            serde_json::from_str(&super::shot_direction_json(-2.0, -2.0)).expect("JSON");
        assert_eq!(low_left["arrow"], "↙");
        assert_eq!(low_left["clock"], 8);
        assert_eq!(super::shot_direction_json(0.0, 0.0), "null");
        assert_eq!(super::shot_direction_json(f64::NAN, 1.0), "null");
    }

    #[test]
    fn fr_live_002_wasm_render_flags_interpolated_segments() {
        let mut trace = super::LiveTrace::new();
        for (index, t_us) in [0.0, 10_000.0, 20_000.0, 40_000.0].into_iter().enumerate() {
            trace.push_sample(index as f64, 0.0, t_us, index as f64 + 1.0);
        }
        let render: serde_json::Value =
            serde_json::from_str(&trace.render_json().expect("render")).expect("JSON");
        assert_eq!(render["segments"][1]["interpolated"], false);
        assert_eq!(render["segments"][2]["interpolated"], true);
    }

    #[test]
    fn fr_det_010_wasm_flagged_join_is_interpolated() {
        let mut trace = super::LiveTrace::new();
        trace.push_sample_flags(0.0, 0.0, 0.0, 1.0, 1.0);
        trace.push_sample_flags(1.0, 0.0, 30_000.0, 2.0, f64::from(0x1001_u16));
        let render: serde_json::Value =
            serde_json::from_str(&trace.render_json().expect("render")).expect("JSON");
        assert_eq!(render["segments"][0]["interpolated"], true);
    }

    #[test]
    fn fr_trk_005_wasm_tracking_quality() {
        let quality: serde_json::Value =
            serde_json::from_str(&super::tracking_quality_json(98.0, 100.0)).expect("JSON");
        assert_eq!(quality["pct"], 98.0);
        assert_eq!(super::tracking_quality_json(1.0, 0.0), "null");
        assert_eq!(super::tracking_quality_json(f64::NAN, 3.0), "null");
        let mut trace = super::LiveTrace::new();
        for index in 0..10 {
            trace.push_sample(
                0.0,
                0.0,
                f64::from(index) * 10_000.0,
                f64::from(index) + 1.0,
            );
        }
        let live: serde_json::Value =
            serde_json::from_str(&trace.tracking_quality_json(10_000).expect("json"))
                .expect("JSON");
        assert_eq!(live["pct"], 100.0);
        assert_eq!(
            trace.sample_times_json().expect("times"),
            "[0,10000,20000,30000,40000,50000,60000,70000,80000,90000]"
        );
    }

    use super::score_json;

    #[test]
    fn fr_mod_005_wasm_validator_and_timeline_preview() {
        let preset = include_str!("../../../data/presets/drill_shot_after_beep.json");
        let valid: serde_json::Value =
            serde_json::from_str(&super::validate_preset_json(preset)).expect("JSON");
        assert_eq!(valid, serde_json::json!({ "ok": true, "problems": [] }));
        let preview: serde_json::Value =
            serde_json::from_str(&super::preset_timeline_json(preset, "")).expect("JSON");
        assert_eq!(preview["ok"], true);
        let timeline = &preview["timeline"];
        assert_eq!(timeline["total"]["min_us"], 230_000_000);
        assert_eq!(timeline["total"]["max_us"], 270_000_000);
        assert_eq!(timeline["open_ended"], false);
        assert_eq!(timeline["steps"][0]["kind"], "timed_series");
        assert_eq!(
            timeline["steps"][0]["windows"][0]["open"]["max_us"],
            8_000_000
        );
        let beep = timeline["signals"]
            .as_array()
            .expect("signals")
            .iter()
            .find(|s| s["type"] == "beep")
            .expect("beep");
        assert_eq!(beep["value"], "short");
        assert_eq!(beep["at"]["min_us"], 4_000_000);

        // A window shorter than 1 s gives the core problem at its field.
        let short = preset.replace("\"open_s\": 10", "\"open_s\": 0.5");
        assert_ne!(short, preset);
        for result in [
            super::validate_preset_json(&short),
            super::preset_timeline_json(&short, ""),
        ] {
            let value: serde_json::Value = serde_json::from_str(&result).expect("JSON");
            assert_eq!(value["ok"], false);
            assert_eq!(value["problems"][0]["path"], "phases[0].windows.open_s");
            let message = value["problems"][0]["message"].as_str().expect("message");
            assert!(message.contains("open_s must be at least 1 s"), "{message}");
        }
        let broken: serde_json::Value =
            serde_json::from_str(&super::preset_timeline_json("{", "")).expect("JSON");
        assert_eq!(broken["ok"], false);
        assert_eq!(broken["problems"][0]["path"], serde_json::Value::Null);
        assert_eq!(broken["timeline"], serde_json::Value::Null);
    }

    #[test]
    fn fr_sco_003_wasm_wrapper_uses_core_scorer() {
        let target = include_str!("../../../data/targets/issf_10m_air_pistol.json");
        let score = score_json(target, 0.0, 0.0, 4.5).expect("valid AP score");
        assert!(score.contains("\"score_tenths\":109"));
    }
}
