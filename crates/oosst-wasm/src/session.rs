//! The rules of a session: scores, corrections, presets and settings.

use crate::{answer, js_error, read, text, write};
use oosst_core::{score_shot, Target};
use serde_json::json;
use wasm_bindgen::prelude::*;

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

/// Validates a target document with the core (FR-SCO-008, docs/07 §3) for
/// the target editor: `{ok: true, result: {name}}` or `{ok: false, message}`.
#[wasm_bindgen]
pub fn validate_target_json(target_json: &str) -> String {
    answer(
        oosst_core::Target::load(target_json)
            .map(|target| json!({ "name": target.name }))
            .map_err(text),
    )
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
    let target: Target = read(target_json).map_err(js_error)?;
    let shots: Vec<CorrectionShot> = serde_json::from_str(shots_json)
        .map_err(|error| JsValue::from_str(&format!("Invalid shot list: {error}")))?;
    let scope: CorrectionScope =
        serde_json::from_value(serde_json::Value::String(scope.into())).map_err(js_error)?;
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
    write(&json!({
        "plan": plan,
        "score": score,
        "moved_shots": shots.iter().filter(|shot| plan.moves_shot(shot.t_us, shot.number)).count(),
        "large_limit_mm": large_correction_limit_mm(&target),
    }))
}

/// Parses and validates a preset with the core rules (FR-MOD-005, docs/12
/// §6). The result is the parsed preset, or the list of problems.
fn checked_preset(
    preset_json: &str,
) -> Result<oosst_core::session::Preset, Vec<serde_json::Value>> {
    use oosst_core::session::{Preset, PresetError};
    let problem =
        |path: Option<String>, message: String| json!({ "path": path, "message": message });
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
    json!({ "ok": problems.is_empty(), "problems": problems }).to_string()
}

/// The timeline preview of a preset, calculated by the core from the
/// engine schedule builder (FR-MOD-005, docs/12 §6). Returns
/// `{"ok": true, "problems": [], "timeline": {...}}`, or `ok` false with
/// the problems of `validate_preset_json` and `timeline` null.
/// `session_target_id` is the target of the New session dialog.
#[wasm_bindgen]
pub fn preset_timeline_json(preset_json: &str, session_target_id: &str) -> String {
    match checked_preset(preset_json) {
        Ok(preset) => json!({
            "ok": true,
            "problems": [],
            "timeline": oosst_core::session::preset_timeline(&preset, session_target_id),
        }),
        Err(problems) => json!({ "ok": false, "problems": problems, "timeline": null }),
    }
    .to_string()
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

#[wasm_bindgen]
pub fn score_json(
    target_json: &str,
    x_mm: f64,
    y_mm: f64,
    projectile_mm: f64,
) -> Result<String, JsValue> {
    let target: Target = read(target_json).map_err(js_error)?;
    let score = score_shot(&target, x_mm, y_mm, projectile_mm)
        .map_err(|error| JsValue::from_str(&format!("Scoring failed: {error:?}")))?;
    write(&score)
}
