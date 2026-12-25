//! Former defaults in stored settings documents (A3, A12, change
//! `settings-new-defaults`; FR-SET-001, FR-SET-011).
//!
//! Until 0.8.6, the station stored each setting, also the settings that
//! had their default value. A new default then never applied to a station
//! with a stored file. Now a stored document has only the changed values,
//! with the mark `changes_only`. [`drop_former_defaults`] is for the
//! documents without this mark.

use super::Settings;
use serde_json::Value;

/// The defaults of 0.8.6 that changed afterwards (`robust-detection`):
/// group, key and former default. The defaults that changed in or before
/// 0.8.6 have their own conversion (`migrate_units`, `migrate_shot`). A
/// document with the mark `changes_only` needs no new entry here.
const FORMER_DEFAULTS: [(&str, &str, f64); 4] = [
    ("d1", "r_max_pct", 25.0),
    ("d2", "min_gradient", 8.0),
    ("gate", "jump_pct", 0.5),
    ("gate", "radius_pct", 8.0),
];

/// One dropped key of [`drop_former_defaults`], for the log (A10).
#[derive(Clone, Debug, PartialEq)]
pub struct DroppedDefault {
    /// For example `gate.radius_pct`.
    pub key: String,
    /// The stored value: the former default.
    pub old: Value,
    /// The default that applies now.
    pub new: Value,
}

/// Removes each value that is equal to a former default from a complete
/// settings document, so that the new default applies. Returns the removed
/// keys. Another value stays: the user selected it.
///
/// Call this function before `migrate_units`: a converted px value can be
/// equal to a former default by chance.
pub fn drop_former_defaults(document: &mut Value) -> Vec<DroppedDefault> {
    let mut dropped = Vec::new();
    for (group, name, former) in FORMER_DEFAULTS {
        let Some(Value::Object(fields)) = document.get_mut(group) else {
            continue;
        };
        let is_former = fields
            .get(name)
            .and_then(Value::as_f64)
            .is_some_and(|value| (value - former).abs() <= 1e-9);
        if !is_former {
            continue;
        }
        let Some(old) = fields.remove(name) else {
            continue;
        };
        let key = format!("{group}.{name}");
        let new = Settings::leaf_schema(&key)
            .and_then(|schema| schema.get("default").cloned())
            .unwrap_or(Value::Null);
        dropped.push(DroppedDefault { key, old, new });
    }
    dropped
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fr_set_001_former_defaults_are_dropped_and_other_values_stay() {
        let mut document = json!({
            "d1": {"r_max_pct": 25.0, "threshold": 90},
            "d2": {"min_gradient": 8},
            "gate": {"jump_pct": 0.7, "radius_pct": 8.0},
        });
        let dropped = drop_former_defaults(&mut document);
        let keys: Vec<&str> = dropped.iter().map(|item| item.key.as_str()).collect();
        assert_eq!(keys, ["d1.r_max_pct", "d2.min_gradient", "gate.radius_pct"]);
        assert_eq!(
            document,
            json!({"d1": {"threshold": 90}, "d2": {}, "gate": {"jump_pct": 0.7}})
        );
        let settings = Settings::default().apply_patch(&document).unwrap();
        let defaults = Settings::default();
        assert_eq!(settings.d1.r_max_pct, defaults.d1.r_max_pct);
        assert_eq!(settings.gate.radius_pct, defaults.gate.radius_pct);
        assert_eq!(settings.gate.jump_pct, 0.7);
    }

    /// A3: an entry is only correct while it is not equal to the default.
    #[test]
    fn fr_set_001_each_former_default_differs_from_the_default() {
        let mut document = json!({"d1": {}, "d2": {}, "gate": {}});
        for (group, name, former) in FORMER_DEFAULTS {
            document[group][name] = json!(former);
        }
        let dropped = drop_former_defaults(&mut document);
        assert_eq!(dropped.len(), FORMER_DEFAULTS.len());
        for item in dropped {
            assert!(item.new.is_number(), "{item:?}");
            assert_ne!(item.new.as_f64(), item.old.as_f64(), "{item:?}");
        }
    }
}
