use oosst_core::{score_shot, Target};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct LiveTrace {
    inner: oosst_core::trace::LiveTrace,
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
    pub fn set_target_radius(&mut self, radius: f64) {
        self.inner.set_target_radius(radius);
    }
    pub fn configure_target_json(&mut self, target_json: &str) -> Result<(), JsValue> {
        let target: Target = serde_json::from_str(target_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        self.inner.configure_target(&target);
        Ok(())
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
    pub fn replay_json(&self, classic: bool, playhead_us: f64) -> Result<String, JsValue> {
        serde_json::to_string(&self.inner.render_at(classic, playhead_us as i64))
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }
    pub fn end_episode(&mut self) {
        self.inner.end_episode();
    }
    pub fn break_path(&mut self) {
        self.inner.break_path();
    }

    pub fn push_sample(&mut self, x_mm: f64, y_mm: f64, t_us: f64, seq: f64) {
        if t_us.is_finite() && seq.is_finite() && t_us >= 0.0 && seq >= 0.0 {
            self.inner.push(x_mm, y_mm, t_us as i64, seq as u64);
        }
    }

    pub fn observe_shot(&mut self, t_us: f64) {
        if t_us.is_finite() && t_us >= 0.0 {
            self.inner.shot(t_us as i64);
        }
    }

    pub fn render_json(&self, classic: bool) -> Result<String, JsValue> {
        serde_json::to_string(&self.inner.render(classic))
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    pub fn render_styled_json(
        &self,
        target_json: &str,
        settings_json: &str,
        classic: bool,
        center_x: f64,
        center_y: f64,
        playhead_us: f64,
    ) -> Result<String, JsValue> {
        let target: Target = serde_json::from_str(target_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let settings: oosst_core::display::DisplaySettings = serde_json::from_str(settings_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        settings.validate().map_err(JsValue::from_str)?;
        let render = if playhead_us.is_finite() && playhead_us >= 0.0 {
            self.inner.render_at(classic, playhead_us as i64)
        } else {
            self.inner.render(classic)
        };
        serde_json::to_string(&oosst_core::display::style_trace(
            render,
            &settings,
            &target,
            classic,
            (center_x, center_y),
        ))
        .map_err(|error| JsValue::from_str(&error.to_string()))
    }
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

#[wasm_bindgen]
pub fn group_summary_json(shots_json: &str) -> Result<String, JsValue> {
    let shots: Vec<oosst_core::analysis::AnalysisShot> =
        serde_json::from_str(shots_json).map_err(|error| JsValue::from_str(&error.to_string()))?;
    serde_json::to_string(&oosst_core::analysis::group_analysis(&shots))
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

/// Whole-session statistics (FR-MET-005, FR-MET-007): `shots_json` is the
/// station's `Shot[]`, `metric_rows_json` the `rows` of a metric collection
/// (`[]` or empty when unavailable). `series_size` defaults to the core's
/// `DEFAULT_SERIES_SIZE` when omitted.
#[wasm_bindgen]
pub fn session_statistics_json(
    shots_json: &str,
    metric_rows_json: &str,
    series_size: Option<u32>,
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
    let statistics = oosst_core::session_stats::session_statistics(&shots, &rows, &options)
        .map_err(|error| JsValue::from_str(&error))?;
    serde_json::to_string(&statistics).map_err(|error| JsValue::from_str(&error.to_string()))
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

#[wasm_bindgen]
pub fn metric_definitions_json() -> Result<String, JsValue> {
    serde_json::to_string(&oosst_core::metrics::definitions())
        .map_err(|error| JsValue::from_str(&error.to_string()))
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
    fn fr_rep_002_recorded_shot_uses_shared_time_colors_and_replay() {
        let mut trace = super::LiveTrace::new();
        let points = r#"[{"x_mm":0,"y_mm":0,"t_us":0,"seq":1,"break_before":true},{"x_mm":10,"y_mm":0,"t_us":100000,"seq":2,"break_before":false}]"#;
        trace.load_recorded_json(points, 50_000.0).expect("load");
        let render: serde_json::Value =
            serde_json::from_str(&trace.render_json(false).expect("render")).expect("JSON");
        assert_eq!(render["points"], 2);
        assert_eq!(render["finished"], true);
        let replay: serde_json::Value =
            serde_json::from_str(&trace.replay_json(false, 50_000.0).expect("replay"))
                .expect("JSON");
        assert_eq!(replay["head"]["x_mm"], 5.0);
    }
    #[test]
    fn fr_live_002_wasm_preserves_trace_timing_colors_and_reset() {
        let mut trace = super::LiveTrace::new();
        trace.push_sample(0.0, 0.0, 0.0, 1.0);
        trace.push_sample(1.0, 0.0, 33_333.0, 2.0);
        trace.observe_shot(33_333.0);
        let render: serde_json::Value =
            serde_json::from_str(&trace.render_json(false).expect("render")).expect("JSON");
        assert_eq!(render["shot_t_us"], 33_333);
        assert_eq!(render["head_color"], "#ed3939");
        trace.end_episode();
        trace.observe_absence(50_000.0);
        trace.push_sample(2.0, 0.0, 1_550_000.0, 3.0);
        let render: serde_json::Value =
            serde_json::from_str(&trace.render_json(false).expect("render")).expect("JSON");
        assert_eq!(render["points"], 1);
        assert_eq!(render["shot_t_us"], serde_json::Value::Null);
    }
    #[test]
    fn fr_met_005_wasm_session_statistics_accepts_station_shots() {
        let shots = r#"[{"number":1,"t_us":0,"x_mm":0,"y_mm":0,"score_int":10,"score_tenths":109,"inner_ten":true,"timing_approx":false},
            {"number":2,"t_us":5000000,"x_mm":3,"y_mm":0,"score_int":9,"score_tenths":95,"inner_ten":false}]"#;
        let rows = r#"[{"number":2,"metrics":{"aiming_time_s":4.5,"low_coverage":false}}]"#;
        let stats: serde_json::Value = serde_json::from_str(
            &super::session_statistics_json(shots, rows, Some(10)).expect("stats"),
        )
        .expect("JSON");
        assert_eq!(stats["total_tenths"], 204);
        assert_eq!(stats["series"][0]["total_tenths"], 204);
        assert_eq!(stats["metrics"][0]["key"], "aiming_time_s");
        assert_eq!(stats["timing"]["duration_s"], 5.0);
        assert!(super::session_statistics_json(shots, "", None).is_ok());
    }
    use super::score_json;

    #[test]
    fn fr_sco_003_wasm_wrapper_uses_core_scorer() {
        let target = include_str!("../../../oosst-spec/data/targets/issf_10m_air_pistol.json");
        let score = score_json(target, 0.0, 0.0, 4.5).expect("valid AP score");
        assert!(score.contains("\"score_tenths\":109"));
    }
}
