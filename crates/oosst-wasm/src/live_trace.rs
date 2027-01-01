//! The trace of the live view and of the replay.

use crate::packed::PackedTrace;
use crate::{js_error, read, write};
use oosst_core::Target;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct LiveTrace {
    pub(crate) inner: oosst_core::trace::LiveTrace,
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
        let points: Vec<oosst_core::trace::TracePoint> = read(points_json).map_err(js_error)?;
        self.inner
            .load_recorded(points, shot_us as i64)
            .map_err(js_error)
    }
    /// Loads a recorded non-shot episode without a shot (FR-REP-005).
    pub fn load_episode_json(&mut self, points_json: &str) -> Result<(), JsValue> {
        let points: Vec<oosst_core::trace::TracePoint> = read(points_json).map_err(js_error)?;
        self.inner.load_recorded_episode(points).map_err(js_error)
    }
    pub fn configure_target_json(&mut self, target_json: &str) -> Result<(), JsValue> {
        let target: Target = read(target_json).map_err(js_error)?;
        self.inner.configure_target(&target);
        self.target = Some(target);
        Ok(())
    }
    /// Sets the control interval C (ms) for the time colours and live
    /// metrics; validated against `metrics.control_time_ms`.
    pub fn set_control_ms(&mut self, control_ms: u32) -> Result<(), JsValue> {
        self.inner.set_control_ms(control_ms).map_err(js_error)
    }
    /// Sets the `metrics` and `trace` settings of the live metrics
    /// (FR-MET-002) and the length of the trace after a shot (FR-TRK-004):
    /// the settings document of the station, or an object
    /// with these two groups. The control time does not change.
    pub fn set_metric_settings_json(&mut self, settings_json: &str) -> Result<(), JsValue> {
        let settings =
            oosst_core::metrics::MetricSettings::from_json(settings_json).map_err(js_error)?;
        self.metric_params = settings.params();
        self.inner.set_post_shot_us(Some(settings.post_shot_us()));
        Ok(())
    }
    /// Control-window metrics of the current trace (`oosst_core::live`),
    /// `null` when the trace is empty or no target is configured. Pass the
    /// scored shot position when the trace's shot is known (NaN otherwise)
    /// and the absolute-ten centre for 10a0. `counted_shots_us` has the
    /// times of the counted shots of the session (FR-TRK-006).
    pub fn live_metrics_json(
        &self,
        center_x: f64,
        center_y: f64,
        shot_x: f64,
        shot_y: f64,
        counted_shots_us: &[f64],
    ) -> Result<String, JsValue> {
        let Some(target) = self.target.as_ref() else {
            return Ok("null".into());
        };
        let params = self
            .metric_params
            .with_control_ms((self.inner.control_us() / 1000) as u32)
            .map_err(js_error)?;
        let shot_position = (shot_x.is_finite() && shot_y.is_finite()).then_some((shot_x, shot_y));
        let center = if center_x.is_finite() && center_y.is_finite() {
            (center_x, center_y)
        } else {
            (0.0, 0.0)
        };
        let counted_shots_us: Vec<i64> = counted_shots_us.iter().map(|t_us| *t_us as i64).collect();
        let metrics = oosst_core::live::live_metrics(
            &self.inner.points(),
            target,
            self.inner.shot_t_us().map(|t_us| (t_us, shot_position)),
            &counted_shots_us,
            center,
            &params,
        );
        write(&metrics)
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
        write(&oosst_core::live::trace_tracking_quality(
            &self.inner.points(),
            i64::from(window_ms) * 1000,
        ))
    }
    /// Sample times (µs) of the current trace, for the ±1 sample replay
    /// steps (FR-REP-002).
    pub fn sample_times_json(&self) -> Result<String, JsValue> {
        let times: Vec<i64> = self.inner.points().iter().map(|point| point.t_us).collect();
        write(&times)
    }
    pub fn set_outside_hold_ms(&mut self, milliseconds: u32) -> Result<(), JsValue> {
        self.inner
            .set_settings(oosst_core::trace::TraceSettings {
                outside_hold_ms: milliseconds,
            })
            .map_err(js_error)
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
        write(&self.inner.render())
    }

    /// The state of the trace without its segments: the phase, the times and
    /// the counts. The views read it for each frame (NFR-PERF-015).
    pub fn state_json(&self) -> Result<String, JsValue> {
        write(&self.inner.render_state())
    }

    /// The complete trace with the time colours of the preset.
    pub fn render_packed(&self) -> Result<PackedTrace, JsValue> {
        PackedTrace::new(self.inner.render()).map_err(js_error)
    }

    /// Sets the target and the display settings of `render_styled`. A view
    /// calls it when one of them changes, not for each frame.
    pub fn set_style_json(
        &mut self,
        target_json: &str,
        settings_json: &str,
    ) -> Result<(), JsValue> {
        let target: Target = read(target_json).map_err(js_error)?;
        let settings: oosst_core::display::DisplaySettings =
            read(settings_json).map_err(js_error)?;
        settings.validate().map_err(js_error)?;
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
        PackedTrace::new(render).map_err(js_error)
    }
}
