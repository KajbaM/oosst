//! Built-in session presets (`data/presets/*.json`, docs/12 §5, FR-SES-001,
//! FR-MOD-001). The station embeds the bundled files and parses them with the
//! core preset model; the rules themselves run in `oosst_core::session`.
//! Custom presets (FR-MOD-005) are in the library; see `crate::presets_api`.

use oosst_core::session::{Preset, PresetError};
use serde_json::{json, Value};

/// `(id, JSON)` of every bundled preset, in docs/12 §5 order.
const BUILT_IN: [(&str, &str); 14] = [
    (
        "free_training",
        include_str!("../../../oosst-spec/data/presets/free_training.json"),
    ),
    (
        "quick_zero_then_free",
        include_str!("../../../oosst-spec/data/presets/quick_zero_then_free.json"),
    ),
    (
        "issf_10m_ap_qualification",
        include_str!("../../../oosst-spec/data/presets/issf_10m_ap_qualification.json"),
    ),
    (
        "issf_10m_ar_qualification",
        include_str!("../../../oosst-spec/data/presets/issf_10m_ar_qualification.json"),
    ),
    (
        "issf_10m_final",
        include_str!("../../../oosst-spec/data/presets/issf_10m_final.json"),
    ),
    (
        "issf_25m_pistol_precision_stage",
        include_str!("../../../oosst-spec/data/presets/issf_25m_pistol_precision_stage.json"),
    ),
    (
        "issf_25m_pistol_rapid_stage",
        include_str!("../../../oosst-spec/data/presets/issf_25m_pistol_rapid_stage.json"),
    ),
    (
        "issf_25m_pistol_full",
        include_str!("../../../oosst-spec/data/presets/issf_25m_pistol_full.json"),
    ),
    (
        "issf_25m_rapid_fire_single_target",
        include_str!("../../../oosst-spec/data/presets/issf_25m_rapid_fire_single_target.json"),
    ),
    (
        "issf_25m_standard_pistol",
        include_str!("../../../oosst-spec/data/presets/issf_25m_standard_pistol.json"),
    ),
    (
        "issf_50m_pistol_qualification",
        include_str!("../../../oosst-spec/data/presets/issf_50m_pistol_qualification.json"),
    ),
    (
        "drill_shot_after_beep",
        include_str!("../../../oosst-spec/data/presets/drill_shot_after_beep.json"),
    ),
    (
        "drill_hold_no_shot",
        include_str!("../../../oosst-spec/data/presets/drill_hold_no_shot.json"),
    ),
    (
        "drill_duel_cycles",
        include_str!("../../../oosst-spec/data/presets/drill_duel_cycles.json"),
    ),
];

/// The bundled preset `id`, parsed and validated by the core.
pub fn built_in(id: &str) -> Result<Preset, String> {
    let (_, source) = BUILT_IN
        .iter()
        .find(|(known, _)| *known == id)
        .ok_or_else(|| format!("Unknown preset {id}"))?;
    let preset: Preset = serde_json::from_str(source).map_err(|error| error.to_string())?;
    preset
        .validate()
        .map_err(|error| format!("Invalid preset {id}: {error}"))?;
    Ok(preset)
}

/// The `source` of a bundled preset in the preset list (docs/16 §4.2).
pub const BUILT_IN_SOURCE: &str = "builtin";

/// True when `id` is the id of a bundled preset. Bundled presets are
/// read-only (FR-MOD-005).
pub fn is_built_in(id: &str) -> bool {
    BUILT_IN.iter().any(|(known, _)| *known == id)
}

/// A new custom preset id, `custom_<uuid>` (FR-MOD-005). The prefix keeps
/// it apart from each built-in id, and it matches `^[a-z0-9_]+$`.
pub fn custom_id() -> String {
    format!("custom_{}", uuid::Uuid::now_v7().simple())
}

/// Gives the document the id `id`, then parses and validates it with the
/// core (A2, FR-MOD-005). Returns the preset and its stored JSON text.
pub fn checked(mut document: Value, id: &str) -> Result<(Preset, String), PresetError> {
    if let Some(object) = document.as_object_mut() {
        object.insert("id".to_owned(), Value::String(id.to_owned()));
    }
    let preset = Preset::from_json(&document.to_string())?;
    let text = serde_json::to_string(&preset).map_err(|e| PresetError::Parse(e.to_string()))?;
    Ok((preset, text))
}

/// One item of the preset list (`GET /api/v1/presets`).
pub fn summary(preset: &Preset, source: &str) -> Value {
    let phases: Vec<Value> = preset
        .phases
        .iter()
        .map(
            |phase| json!({"kind": phase.kind, "label": phase.label, "shot_kind": phase.shot_kind}),
        )
        .collect();
    json!({
        "id": preset.id,
        "name": preset.name,
        "source": source,
        "discipline": preset.discipline,
        "start": preset.start,
        "phases": phases,
    })
}

/// Summary list of the bundled presets, in docs/12 §5 order.
pub fn list() -> Value {
    let items: Vec<Value> = BUILT_IN
        .iter()
        .filter_map(|(id, _)| built_in(id).ok())
        .map(|preset| summary(&preset, BUILT_IN_SOURCE))
        .collect();
    Value::Array(items)
}

/// The full preset document (`GET /api/v1/presets/{id}`).
pub fn document(id: &str) -> Option<Value> {
    built_in(id)
        .ok()
        .and_then(|preset| serde_json::to_value(preset).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_ses_001_every_bundled_preset_loads_and_is_listed() {
        let list = list();
        let ids: Vec<&str> = list
            .as_array()
            .expect("array")
            .iter()
            .filter_map(|item| item["id"].as_str())
            .collect();
        assert_eq!(ids.len(), BUILT_IN.len());
        assert_eq!(ids[0], "free_training");
        for (id, _) in BUILT_IN {
            assert_eq!(built_in(id).expect("valid preset").id, id);
        }
        assert!(built_in("nope").is_err());
        assert!(document("issf_10m_ap_qualification").is_some());
        assert!(list
            .as_array()
            .expect("array")
            .iter()
            .all(|item| item["source"] == BUILT_IN_SOURCE));
    }
}
