//! Built-in session presets (`data/presets/*.json`, docs/12 §5, FR-SES-001,
//! FR-MOD-001). The station embeds the bundled files and parses them with the
//! core preset model; the rules themselves run in `oosst_core::session`.

use oosst_core::session::Preset;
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

/// Summary list for the New-session dialog (`GET /api/v1/presets`).
pub fn list() -> Value {
    let items: Vec<Value> = BUILT_IN
        .iter()
        .filter_map(|(id, _)| built_in(id).ok())
        .map(|preset| {
            let phases: Vec<Value> = preset
                .phases
                .iter()
                .map(|phase| json!({"kind": phase.kind, "label": phase.label, "shot_kind": phase.shot_kind}))
                .collect();
            json!({
                "id": preset.id,
                "name": preset.name,
                "discipline": preset.discipline,
                "start": preset.start,
                "phases": phases,
            })
        })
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
    }
}
