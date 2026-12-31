//! The usable part of a stored settings document (NFR-REL-022).

use super::{merge_patch, SettingLeaf, Settings};
use serde_json::{json, Map, Value};

/// The usable part of a stored patch.
pub struct UsablePatch {
    /// The patch without the refused values.
    pub patch: Value,
    /// The settings with this patch.
    pub settings: Settings,
    /// One text for each refused value.
    pub refused: Vec<String>,
}

impl Settings {
    /// Reads a stored settings document: a patch over the defaults. A value
    /// that is not valid does not change the other values: its setting has
    /// the default. Also returns one text for each value that was refused.
    pub fn recover(document: &Value) -> (Settings, Vec<String>) {
        let usable = Settings::default().usable_patch(document);
        (usable.settings, usable.refused)
    }

    /// Applies the values of the stored `patch` that are valid. A refused
    /// value does not change the other values.
    pub fn usable_patch(&self, patch: &Value) -> UsablePatch {
        let mut usable = UsablePatch {
            patch: Value::Object(Map::new()),
            settings: self.clone(),
            refused: Vec::new(),
        };
        match self.apply_patch(patch) {
            Ok(settings) => {
                usable.settings = settings;
                usable.patch = patch.clone();
                return usable;
            }
            Err(error) => usable.refused = error.0,
        }
        let Value::Object(groups) = patch else {
            return usable;
        };
        let mut rest = Vec::new();
        single_values(&Settings::leaves(), &[], groups, &mut rest);
        // A limit between two settings can refuse a value until the other
        // value is there, so a refused value gets a new try after each run
        // that accepted a value.
        loop {
            let before = rest.len();
            usable.refused.clear();
            rest.retain(|single| match usable.settings.apply_patch(single) {
                Ok(next) => {
                    usable.settings = next;
                    merge_patch(&mut usable.patch, single);
                    false
                }
                Err(error) => {
                    usable.refused.extend(error.0);
                    true
                }
            });
            if rest.is_empty() || rest.len() == before {
                return usable;
            }
        }
    }
}

/// One patch for each setting of `group`. A key that is not a setting and
/// not a group of settings is one patch, which the check refuses.
fn single_values(
    leaves: &[SettingLeaf],
    path: &[&str],
    group: &Map<String, Value>,
    patches: &mut Vec<Value>,
) {
    for (name, value) in group {
        let path = [path, &[name.as_str()]].concat();
        let prefix = format!("{}.", path.join("."));
        match value {
            Value::Object(children) if leaves.iter().any(|leaf| leaf.key.starts_with(&prefix)) => {
                single_values(leaves, &path, children, patches);
            }
            _ => {
                let patch = path
                    .iter()
                    .rev()
                    .fold(value.clone(), |inner, name| json!({ *name: inner }));
                patches.push(patch);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The document that has only the values of `patch`.
    fn with(patch: &Value) -> Settings {
        Settings::default().apply_patch(patch).expect("valid")
    }

    #[test]
    fn nfr_rel_022_a_refused_value_does_not_change_the_other_values() {
        let good = json!({"d1": {"threshold": 70}, "station": {"lane_number": 3}});
        assert_eq!(Settings::recover(&good), (with(&good), Vec::new()));
        for (bad, key) in [
            (json!({"kf": {"q": 0.0}}), "kf.q"),
            (json!({"kf": {"q": "fast"}}), "kf.q"),
            (json!({"d1": {"future": 1}}), "future"),
            (json!({"future": {"a": 1, "b": 2}}), "future"),
            (json!({"gate": 5}), "gate"),
        ] {
            let mut document = good.clone();
            merge_patch(&mut document, &bad);
            let (settings, refused) = Settings::recover(&document);
            assert_eq!(settings, with(&good), "{bad}");
            assert_eq!(refused.len(), 1, "{bad}: {refused:?}");
            assert!(refused[0].contains(key), "{refused:?}");
        }
    }

    /// The smallest disc is above the largest disc of the defaults, so it is
    /// valid only together with the other value.
    #[test]
    fn nfr_rel_022_two_values_with_a_common_limit_stay_together() {
        let largest = Settings::default().d1.r_max_pct;
        let pair = json!({"d1": {"r_min_pct": largest + 1.0, "r_max_pct": largest + 2.0}});
        let mut document = pair.clone();
        merge_patch(&mut document, &json!({"kf": {"q": 0.0}}));
        let (settings, refused) = Settings::recover(&document);
        assert_eq!(settings, with(&pair));
        assert_eq!(refused.len(), 1, "{refused:?}");
    }

    /// The layer of an equipment profile: the result has the good values and
    /// keeps the settings below it.
    #[test]
    fn nfr_rel_022_a_patch_keeps_its_good_values() {
        let app = with(&json!({"station": {"lane_number": 3}}));
        let good = json!({"d1": {"threshold": 70}});
        let mut layer = good.clone();
        merge_patch(&mut layer, &json!({"d1": {"future": 1}}));
        let usable = app.usable_patch(&layer);
        assert_eq!(usable.patch, good);
        assert_eq!(usable.settings, app.apply_patch(&good).expect("valid"));
        assert_eq!(usable.refused.len(), 1, "{:?}", usable.refused);
    }

    #[test]
    fn nfr_rel_022_a_document_that_is_no_object_gives_the_defaults() {
        let (settings, refused) = Settings::recover(&json!(5));
        assert_eq!(settings, Settings::default());
        assert!(!refused.is_empty());
    }
}
