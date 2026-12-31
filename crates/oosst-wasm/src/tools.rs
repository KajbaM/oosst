//! The calculators of the Tools page (docs/10 §7, docs/06 §3).

use oosst_core::geometry::{self, ToolInputError};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::json;
use wasm_bindgen::prelude::*;

/// The answer of a tool: `{"ok": true, "result": {...}}`, or
/// `{"ok": false, "field": "<input field or null>", "message": "..."}`.
/// `field` is null when the input JSON does not parse.
fn tool_answer<I: DeserializeOwned, R: Serialize>(
    input_json: &str,
    tool: impl FnOnce(&I) -> Result<R, ToolInputError>,
) -> String {
    match serde_json::from_str::<I>(input_json) {
        Err(error) => json!({ "ok": false, "field": null, "message": error.to_string() }),
        Ok(input) => match tool(&input) {
            Ok(result) => json!({ "ok": true, "result": result }),
            Err(error) => {
                json!({ "ok": false, "field": error.field, "message": error.to_string() })
            }
        },
    }
    .to_string()
}

/// The Reduced distance tool (FR-TOOL-002, FR-TOOL-003, docs/10 §7). The
/// input is `ReducedDistanceInput` as JSON, in mm.
#[wasm_bindgen]
pub fn reduced_distance_json(input_json: &str) -> String {
    tool_answer(input_json, geometry::reduced_distance)
}

/// The lens calculator (FR-TOOL-004, docs/06 §3). The input is `LensInput`
/// as JSON; `given` is `{"black_px": n}` or `{"focal_mm": n}`.
#[wasm_bindgen]
pub fn lens_json(input_json: &str) -> String {
    tool_answer(input_json, geometry::lens)
}

/// The lens comparison (FR-TOOL-006). The input is `LensTableInput` as JSON.
#[wasm_bindgen]
pub fn lens_table_json(input_json: &str) -> String {
    tool_answer(input_json, geometry::lens_table)
}

/// The practice distance of an existing card (FR-TOOL-007). The input is
/// `CardDistanceInput` as JSON.
#[wasm_bindgen]
pub fn card_distance_json(input_json: &str) -> String {
    tool_answer(input_json, geometry::card_distance)
}

/// The clicks of the sight (FR-TOOL-008). The input is `SightInput` as JSON.
#[wasm_bindgen]
pub fn sight_clicks_json(input_json: &str) -> String {
    tool_answer(input_json, geometry::sight_clicks)
}

/// The page layout of the target print tool (FR-TOOL-001, docs/13 §9).
/// The input is `PrintLayoutInput` as JSON; `paper` is `"a4"`, `"a3"`,
/// `"letter"` or `{"custom": {"width_mm": w, "height_mm": h}}`.
#[wasm_bindgen]
pub fn print_layout_json(input_json: &str) -> String {
    tool_answer(input_json, geometry::print_layout)
}
