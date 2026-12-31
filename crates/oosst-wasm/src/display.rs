//! The colours, the display settings and the drawing values of the views.

use crate::{js_error, read, write};
use oosst_core::Target;
use serde_json::json;
use wasm_bindgen::prelude::*;

/// The colour intervals of the preset "OOSST default" as a
/// `display.trace_colors` value: the start of a custom preset (FR-PAR-002).
/// `control_ms` is the control time C.
#[wasm_bindgen]
pub fn preset_trace_colors_json(control_ms: u32) -> Result<String, JsValue> {
    let model = oosst_core::time_colors::TimeColorModel::preset(i64::from(control_ms) * 1000);
    write(&model.to_settings())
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
        read(input).map_err(js_error)?
    };
    settings.validate().map_err(js_error)?;
    write(&settings)
}

/// Reads the stored `oosst.v1.view.target.display` object (docs/13 §1.1).
/// A field that is not valid gives its schema default; the other fields
/// stay. Text that is not JSON gives all defaults.
#[wasm_bindgen]
pub fn stored_display_settings_json(stored: &str) -> Result<String, JsValue> {
    let value = serde_json::from_str(stored).unwrap_or(serde_json::Value::Null);
    write(&oosst_core::display::DisplaySettings::from_stored(&value))
}

/// The 10-ring and 9-ring reference distances of the live graphs
/// (FR-COACH-004): `[{score, distance_mm}]` with the scoring thresholds of
/// the core. A ring that the target does not define gives no entry.
#[wasm_bindgen]
pub fn ring_reference_json(target_json: &str, projectile_mm: f64) -> Result<String, JsValue> {
    let target: Target = read(target_json).map_err(js_error)?;
    let lines: Vec<serde_json::Value> = [10, 9]
        .into_iter()
        .filter_map(|score| {
            oosst_core::ring_score_limit_mm(&target, score, projectile_mm)
                .map(|distance_mm| json!({"score": score, "distance_mm": distance_mm}))
        })
        .collect();
    write(&lines)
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
    json!({
        "direction_deg": theta,
        "clock": clock_position(theta),
        "arrow": arrow.symbol().to_string(),
        "arrow_index": arrow_index,
    })
    .to_string()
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
