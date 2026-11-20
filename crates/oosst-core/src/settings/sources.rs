//! Source layer of each setting (FR-SET-012, `oosst-spec/docs/14` §6).

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

use super::Settings;

/// The layer that gives the effective value of a setting. A key without an
/// entry has its built-in default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingSource {
    /// The app settings layer differs from the default.
    App,
    /// The current equipment profile sets the key.
    Equipment,
}

/// The value at a dotted key, or `None`.
fn at<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    key.split('.').try_fold(value, |node, part| node.get(part))
}

impl Settings {
    /// The source layer of each leaf key that does not have its default
    /// (FR-SET-012). `app` is the app layer; `equipment` is the RFC 7386
    /// patch of the current equipment profile. The equipment layer wins over
    /// the app layer. The map is sorted by key (deterministic output).
    #[must_use]
    pub fn leaf_sources(app: &Settings, equipment: &Value) -> BTreeMap<String, SettingSource> {
        let app = serde_json::to_value(app).unwrap_or(Value::Null);
        let mut out = BTreeMap::new();
        for leaf in Settings::leaves() {
            if at(equipment, &leaf.key).is_some_and(|value| !value.is_null()) {
                out.insert(leaf.key, SettingSource::Equipment);
            } else if at(&app, &leaf.key).is_some_and(|value| *value != leaf.default) {
                out.insert(leaf.key, SettingSource::App);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fr_set_012_default_app_equipment_and_reset() {
        let mut app = Settings::default();
        assert!(Settings::leaf_sources(&app, &json!({})).is_empty());
        app.metrics.followthrough_ms = 700;
        let sources = Settings::leaf_sources(&app, &json!({}));
        assert_eq!(sources.len(), 1);
        assert_eq!(sources["metrics.followthrough_ms"], SettingSource::App);
        // The equipment layer wins, also over an app value of the same key.
        let mut both = app.clone();
        both.d1.threshold = 90;
        let layer = json!({"d1": {"threshold": 70}});
        let sources = Settings::leaf_sources(&both, &layer);
        assert_eq!(sources["d1.threshold"], SettingSource::Equipment);
        assert_eq!(
            Settings::leaf_sources(&both, &json!({}))["d1.threshold"],
            SettingSource::App
        );
        // A null in the layer is a reset, not a value.
        let sources = Settings::leaf_sources(&app, &json!({"d1": {"threshold": null}}));
        assert!(!sources.contains_key("d1.threshold"));
        // A reset to the default removes the entry.
        app.metrics.followthrough_ms = Settings::default().metrics.followthrough_ms;
        assert!(Settings::leaf_sources(&app, &json!({})).is_empty());
    }

    #[test]
    fn fr_set_012_sources_serialize_in_snake_case() {
        assert_eq!(
            serde_json::to_value(SettingSource::Equipment).expect("json"),
            "equipment"
        );
        assert_eq!(
            serde_json::to_value(SettingSource::App).expect("json"),
            "app"
        );
    }
}
