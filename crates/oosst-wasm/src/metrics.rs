//! The metrics and the statistics of a session.

use crate::{answer, js_error, read, score_mode_of, text, write};
use oosst_core::Target;
use serde_json::json;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn group_summary_json(shots_json: &str) -> Result<String, JsValue> {
    let shots: Vec<oosst_core::analysis::AnalysisShot> = read(shots_json).map_err(js_error)?;
    write(&oosst_core::analysis::group_analysis(&shots))
}

/// The live centre of 10a0 for each shot kind (FR-MET-002, docs/11 §2.2):
/// `{"match": [x, y], …}` in mm. `shots_json` lists the shots that count in
/// the statistics, with `x_mm`, `y_mm` and `kind`.
#[wasm_bindgen]
pub fn kind_centers_json(shots_json: &str) -> Result<String, JsValue> {
    use oosst_core::session::ShotKind;
    let shots: Vec<oosst_core::metrics::CenterShot> = read(shots_json).map_err(js_error)?;
    let centers: std::collections::BTreeMap<ShotKind, (f64, f64)> = [
        ShotKind::Match,
        ShotKind::Practice,
        ShotKind::Sighter,
        ShotKind::Calibration,
    ]
    .into_iter()
    .map(|kind| (kind, oosst_core::metrics::kind_center(&shots, kind)))
    .collect();
    write(&centers)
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
    let shots: Vec<oosst_core::session_stats::SessionShot> = read(shots_json).map_err(js_error)?;
    let rows: Vec<oosst_core::session_stats::MetricRow> = if metric_rows_json.is_empty() {
        Vec::new()
    } else {
        read(metric_rows_json).map_err(js_error)?
    };
    let mut options = oosst_core::session_stats::SessionStatsOptions::default();
    if let Some(size) = series_size {
        options.series_size = size as usize;
    }
    if let Some(window) = trend_window {
        options.trend_window = window as usize;
    }
    options.score_mode = score_mode_of(score_mode).map_err(js_error)?;
    let statistics =
        oosst_core::session_stats::session_statistics(&shots, &rows, &options).map_err(js_error)?;
    write(&statistics)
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
        read(input).map_err(js_error)?
    };
    settings.validate().map_err(js_error)?;
    write(&settings)
}

/// Correlation of two paired metric lists (FR-MET-006, docs/11 §5).
/// `xs_json` and `ys_json` are JSON arrays of numbers or `null`;
/// `min_n` is `analysis.min_n_correlation`. Returns `{ok: true, result}`
/// or `{ok: false, message}`.
#[wasm_bindgen]
pub fn correlation_json(xs_json: &str, ys_json: &str, min_n: u32) -> String {
    let read = |list: &str| read::<Vec<Option<f64>>>(list);
    answer(read(xs_json).and_then(|xs| {
        let ys = read(ys_json)?;
        if xs.len() != ys.len() {
            return Err("The lists have different lengths".to_owned());
        }
        Ok(oosst_core::metrics::correlation(&xs, &ys, min_n))
    }))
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
    let window = || {
        let points: Vec<oosst_core::trace::TracePoint> = read(points_json)?;
        let target: Target = read(target_json)?;
        let params = if settings_json.is_empty() {
            MetricParams::default()
        } else {
            MetricParams::from_settings_json(settings_json)?
        };
        let (from_us, to_us) = (from_us as i64, to_us as i64);
        let smoothing_ms = params.speed_smoothing_ms;
        Ok(oosst_core::metrics::window_metrics(
            &points,
            &target,
            from_us,
            to_us,
            smoothing_ms,
        ))
    };
    answer(window())
}

/// The trend of one metric versus the shot number (FR-MET-007).
/// `points_json` is `[[number, value | null], …]`; `window` is
/// `analysis.moving_average_window`. Returns `{ok: true, result}` or
/// `{ok: false, message}`.
#[wasm_bindgen]
pub fn metric_trend_json(points_json: &str, window: u32, key: &str) -> String {
    let points = read::<Vec<(u32, Option<f64>)>>(points_json);
    let window = window as usize;
    answer(points.map(|points| oosst_core::session_stats::metric_trend(&points, window, key)))
}

/// Histogram bins of the finite values (FR-REP-006). `values_json` is a
/// JSON array of numbers or `null`. Returns `{ok, result}` or `{ok, message}`.
#[wasm_bindgen]
pub fn histogram_json(values_json: &str, bins: u32) -> String {
    let values = read::<Vec<Option<f64>>>(values_json);
    answer(values.map(|values| {
        let values: Vec<f64> = values.into_iter().flatten().collect();
        oosst_core::metrics::histogram(&values, bins as usize)
    }))
}

/// Mean y per x bucket of `width` (FR-REP-006). `pairs_json` is
/// `[[x, y], …]`. Returns `{ok, result}` or `{ok, message}`.
#[wasm_bindgen]
pub fn bucket_means_json(pairs_json: &str, width: f64) -> String {
    let pairs = read::<Vec<(f64, f64)>>(pairs_json);
    answer(pairs.map(|pairs| oosst_core::metrics::bucket_means(&pairs, width)))
}

/// The scope curves and the mean shift curve of the scope graphs
/// (FR-PAR-005). `traces_json` is `[{shot_us, points}]`. Returns
/// `{ok: true, result: {curves, shift}}` or `{ok: false, message}`.
#[wasm_bindgen]
pub fn scope_curves_json(traces_json: &str, target_json: &str) -> String {
    let curves = || {
        let traces: Vec<oosst_core::metrics::ScopeTrace> = read(traces_json)?;
        let target: Target = read(target_json)?;
        Ok(json!({
            "curves": oosst_core::metrics::scope_curves(&traces, &target),
            "shift": oosst_core::metrics::mean_shift(&traces, &target),
        }))
    };
    answer(curves())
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
    let estimate = || {
        let shots: Vec<(f64, f64)> = read(shots_json)?;
        let target: Target = read(target_json)?;
        let seed = u64::from(seed);
        Ok(oosst_core::metrics::probability(
            &shots, &target, sigma_mm, samples, seed,
        ))
    };
    answer(estimate())
}

#[wasm_bindgen]
pub fn metric_definitions_json() -> Result<String, JsValue> {
    write(&oosst_core::metrics::definitions())
}

/// The default columns of the shot table (docs/11 §2, A3).
#[wasm_bindgen]
pub fn shot_table_columns_json() -> Result<String, JsValue> {
    write(oosst_core::metrics::SHOT_TABLE_COLUMNS)
}

/// The default metric selection and the presets, keys in registry order
/// (FR-MET-011, docs/11 §2.6). The UI has no metric list of its own.
#[wasm_bindgen]
pub fn metric_presets_json() -> Result<String, JsValue> {
    write(&oosst_core::metrics::metric_presets())
}

/// The stream-kind registry with channels, units, scales and semantic
/// tags (FR-EXT-001, docs/18 §1 X1).
#[wasm_bindgen]
pub fn stream_kinds_json() -> Result<String, JsValue> {
    write(&oosst_core::stream::descriptors())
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
    let points = || {
        let kind = StreamKind::from_id(kind).map_err(text)?;
        let meta = read(meta_json)?;
        let chunks = split_chunks(chunks).map_err(text)?;
        let range = (from_us as i64, to_us as i64);
        series(kind, rate_hz, &meta, chunks, range, max_points as usize).map_err(text)
    };
    answer(points())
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

/// The difference of two values of the metric `key` (FR-HIST-005): `a - b`,
/// and for a direction the shortest turn from `b` to `a`.
#[wasm_bindgen]
#[must_use]
pub fn metric_difference(key: &str, a: f64, b: f64) -> f64 {
    oosst_core::metrics::angles::difference(key, a, b)
}
