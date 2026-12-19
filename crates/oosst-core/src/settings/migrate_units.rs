//! Conversion of the former detection settings in camera pixels to % of
//! the image width (A12, change `detection-relative-units`; FR-DET-001,
//! FR-DET-002, FR-DET-008).
//!
//! A former settings document has `gate.jump_px`, `d1.r_min_px`,
//! `d1.r_max_px` and `d2.inlier_tol_px`. [`migrate_units`] converts them to
//! `gate.jump_pct`, `d1.r_min_pct`, `d1.r_max_pct` and `d2.inlier_tol_pct`.
//! The function is pure: the station finds the image width and logs each
//! returned change with the old and the new value (A10).

use super::Settings;
use serde_json::Value;

/// The image width that converts a stored px value when no camera mode
/// and no calibration gives a width, px.
pub const REFERENCE_WIDTH_PX: u32 = 1280;

/// The context of one conversion of [`migrate_units`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitContext {
    /// The image width of the saved camera mode, or of the calibration of
    /// a stored session, px. `None` uses [`REFERENCE_WIDTH_PX`].
    pub image_width: Option<u32>,
    /// Keep a value that is equal to the former default. True for a stored
    /// session, so that a recompute gives the same px values (A9). False
    /// for the app settings file, an equipment layer and an imported file:
    /// a former default is dropped, so the new default applies.
    pub keep_defaults: bool,
}

/// One converted key of [`migrate_units`], for the log (A10).
#[derive(Clone, Debug, PartialEq)]
pub struct UnitKeyChange {
    /// The former key, for example `gate.jump_px`.
    pub old_key: String,
    /// The stored value of the former key.
    pub old: Value,
    /// The new key, for example `gate.jump_pct`.
    pub new_key: String,
    /// The value of the new key after the conversion: the converted value,
    /// the value that the document had already, or the new default when
    /// the value is dropped.
    pub new: Value,
    /// The image width that converted the value, px.
    pub width_px: u32,
}

/// The former keys: group, former key, new key and former default in px.
const KEYS: [(&str, &str, &str, f64); 4] = [
    ("gate", "jump_px", "jump_pct", 6.0),
    ("d1", "r_min_px", "r_min_pct", 10.0),
    ("d1", "r_max_px", "r_max_pct", 300.0),
    ("d2", "inlier_tol_px", "inlier_tol_pct", 1.0),
];

/// Converts the former px detection settings of a settings document or
/// merge patch in place, and returns each converted key in the order of
/// [`KEYS`]. A document without former keys does not change and gives an
/// empty list.
///
/// - A value equal to the former default (6, 10, 300, 1.0) is dropped,
///   so the new default applies, unless `keep_defaults`.
/// - Another number converts to pct = px · 100 / W, with W the
///   `image_width` of the context, else [`REFERENCE_WIDTH_PX`]. A value
///   outside the range of the new key goes to the nearest limit.
/// - `null` (a reset in a merge patch) stays `null`.
/// - A value that is not a number is dropped.
/// - A new key that the document already has keeps its value.
pub fn migrate_units(document: &mut Value, context: UnitContext) -> Vec<UnitKeyChange> {
    let width = context
        .image_width
        .filter(|width| *width > 0)
        .unwrap_or(REFERENCE_WIDTH_PX);
    let mut changes = Vec::new();
    for (group, old_name, new_name, former_default) in KEYS {
        let Some(Value::Object(fields)) = document.get_mut(group) else {
            continue;
        };
        let Some(old) = fields.remove(old_name) else {
            continue;
        };
        if !fields.contains_key(new_name) {
            if let Some(new) = converted(&old, context, width, former_default, group, new_name) {
                fields.insert(new_name.to_owned(), new);
            }
        }
        let new = fields
            .get(new_name)
            .filter(|value| !value.is_null())
            .cloned()
            .unwrap_or_else(|| default_of(group, new_name));
        changes.push(UnitKeyChange {
            old_key: format!("{group}.{old_name}"),
            old,
            new_key: format!("{group}.{new_name}"),
            new,
            width_px: width,
        });
    }
    changes
}

/// The value of the new key for the stored value `old`, or `None` when
/// the new default applies.
fn converted(
    old: &Value,
    context: UnitContext,
    width: u32,
    former_default: f64,
    group: &str,
    new_name: &str,
) -> Option<Value> {
    if old.is_null() {
        return Some(Value::Null);
    }
    let px = old.as_f64().filter(|px| px.is_finite())?;
    // The former defaults are 6, 10, 300 and 1.0: a stored default is
    // equal to one of them, without a rounding error.
    let is_former_default = (px - former_default).abs() <= 1e-9;
    if is_former_default && !context.keep_defaults {
        return None;
    }
    let pct = px * 100.0 / f64::from(width);
    Some(Value::from(clamped(pct, group, new_name)))
}

/// `pct` limited to the range of the new key in the settings schema (A3).
fn clamped(pct: f64, group: &str, new_name: &str) -> f64 {
    let schema = Settings::leaf_schema(&format!("{group}.{new_name}")).unwrap_or(Value::Null);
    let limit = |name: &str| schema.get(name).and_then(Value::as_f64);
    let pct = limit("minimum").map_or(pct, |min| pct.max(min));
    limit("maximum").map_or(pct, |max| pct.min(max))
}

/// The default of the new key `group.new_name`.
fn default_of(group: &str, new_name: &str) -> Value {
    serde_json::to_value(Settings::default())
        .ok()
        .and_then(|defaults| defaults.get(group)?.get(new_name).cloned())
        .unwrap_or(Value::Null)
}
