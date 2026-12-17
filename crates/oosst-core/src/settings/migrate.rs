//! Conversion of the former per-fire-mode shot settings (A12, change
//! `simple-shot-trigger`, design decision 6).
//!
//! A former settings document has `shot.gates.<dry|air|cartridge>.G1…G7`
//! and `shot.delay_us.<dry|air|cartridge>`. [`migrate_shot`] converts them
//! to the one gate set `shot.gates.<name>` (FR-SHOT-004) and to the delays
//! `shot.delay_us.dry` and `shot.delay_us.live` (FR-SHOT-007). The function
//! is pure: the station finds the context and logs each returned change
//! with the old and the new value (A10).

use super::GateSet;
use crate::audio::FireMode;
use serde_json::{Map, Value};

/// The context of one conversion (design decision 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MigrateContext {
    /// The gate set that gives the new gate values: the fire mode of the
    /// newest session, else `dry`. G7 always comes from `cartridge`.
    pub source_fire_mode: FireMode,
    /// The fire mode whose delay becomes `shot.delay_us.live`: the fire
    /// mode of the gun type of the equipment profile, else `air`.
    pub live_fire_mode: FireMode,
    /// Keep a value that is equal to the former default. True for a stored
    /// session, so that its record stays exact (A9). False for the app
    /// settings file, an equipment layer and an imported file: a former
    /// default is dropped, so the new default applies.
    pub keep_defaults: bool,
}

/// One converted key of [`migrate_shot`], for the log (A10).
#[derive(Clone, Debug, PartialEq)]
pub struct ShotKeyChange {
    /// The former key, for example `shot.gates.air.G5`.
    pub old_key: String,
    /// The stored value of the former key.
    pub old: Value,
    /// The new key, or `None` when no new key takes the value (for
    /// example G5 of a fire mode that is not the source, or G7 of `air`).
    pub new_key: Option<String>,
    /// The value of the new key after the conversion: the stored value,
    /// or the new default when the value is dropped. `None` when
    /// `new_key` is `None`.
    pub new: Option<Value>,
}

/// The former fire modes, in the order of the former schema.
const FIRE_MODES: [FireMode; 3] = [FireMode::Dry, FireMode::Air, FireMode::Cartridge];

/// The new gate key of each former stage, G1 to G7.
const STAGES: [(&str, &str); 7] = [
    ("G1", "session"),
    ("G2", "level"),
    ("G3", "refractory"),
    ("G4", "aiming"),
    ("G5", "relative_level"),
    ("G6", "fingerprint"),
    ("G7", "recoil"),
];

/// The former default of a stage of a fire mode (docs/09 §5 table before
/// the change): G1 to G6 on, G7 on only for `cartridge`.
fn former_default(stage: &str, mode: FireMode) -> bool {
    stage != "G7" || mode == FireMode::Cartridge
}

/// Converts the former per-fire-mode shot settings of a settings document
/// or merge patch in place, and returns each converted key in a fixed
/// order: the gates by fire mode and stage, then the delays. A document
/// without former keys does not change and gives an empty list.
///
/// - Gates: each new key takes its stage of the `source_fire_mode` set.
///   `shot.gates.recoil` takes G7 of the `cartridge` set, because G7
///   checks only cartridge shots. A value equal to the former default is
///   dropped unless `keep_defaults`. The other values have no new key.
/// - Delays: `dry` keeps `delay_us.dry`; `live` takes
///   `delay_us.<live_fire_mode>`. A value of 0 is dropped unless
///   `keep_defaults`.
/// - A new key that the document already has keeps its value.
pub fn migrate_shot(document: &mut Value, context: MigrateContext) -> Vec<ShotKeyChange> {
    let mut changes = Vec::new();
    let Some(shot) = document.get_mut("shot").and_then(Value::as_object_mut) else {
        return changes;
    };
    if let Some(Value::Object(gates)) = shot.get_mut("gates") {
        migrate_gates(gates, context, &mut changes);
        if gates.is_empty() {
            shot.remove("gates");
        }
    }
    if let Some(Value::Object(delays)) = shot.get_mut("delay_us") {
        migrate_delays(delays, context, &mut changes);
        if delays.is_empty() {
            shot.remove("delay_us");
        }
    }
    changes
}

fn migrate_gates(
    gates: &mut Map<String, Value>,
    context: MigrateContext,
    changes: &mut Vec<ShotKeyChange>,
) {
    // A former set is an object under a fire mode name.
    let sets: Vec<(FireMode, Map<String, Value>)> = FIRE_MODES
        .into_iter()
        .filter_map(|mode| match gates.get(mode.as_str()) {
            Some(Value::Object(set)) => Some((mode, set.clone())),
            _ => None,
        })
        .collect();
    if sets.is_empty() {
        return;
    }
    for (mode, _) in &sets {
        gates.remove(mode.as_str());
    }
    // Serialising a struct of booleans cannot fail.
    let defaults = serde_json::to_value(GateSet::default()).unwrap_or(Value::Null);
    for (mode, set) in &sets {
        for (stage, value) in set {
            let old_key = format!("shot.gates.{}.{stage}", mode.as_str());
            let target = STAGES.iter().find(|(code, _)| code == stage);
            let source = if stage == "G7" {
                FireMode::Cartridge
            } else {
                context.source_fire_mode
            };
            let Some((_, key)) = target.filter(|_| *mode == source) else {
                changes.push(ShotKeyChange {
                    old_key,
                    old: value.clone(),
                    new_key: None,
                    new: None,
                });
                continue;
            };
            let former = Value::Bool(former_default(stage, *mode));
            if !gates.contains_key(*key) && (context.keep_defaults || *value != former) {
                gates.insert((*key).to_owned(), value.clone());
            }
            let new = gates
                .get(*key)
                .or_else(|| defaults.get(*key))
                .cloned()
                .unwrap_or(Value::Null);
            changes.push(ShotKeyChange {
                old_key,
                old: value.clone(),
                new_key: Some(format!("shot.gates.{key}")),
                new: Some(new),
            });
        }
    }
}

fn migrate_delays(
    delays: &mut Map<String, Value>,
    context: MigrateContext,
    changes: &mut Vec<ShotKeyChange>,
) {
    // `dry` has the same name in both schemas: only `air` or `cartridge`
    // marks a former document.
    if !delays.contains_key("air") && !delays.contains_key("cartridge") {
        return;
    }
    let live_mode = match context.live_fire_mode {
        FireMode::Cartridge => FireMode::Cartridge,
        FireMode::Air | FireMode::Dry => FireMode::Air,
    };
    let zero = Value::from(0);
    if let Some(dry) = delays.get("dry").cloned() {
        if !context.keep_defaults && dry == zero {
            delays.remove("dry");
            changes.push(ShotKeyChange {
                old_key: "shot.delay_us.dry".to_owned(),
                old: dry,
                new_key: Some("shot.delay_us.dry".to_owned()),
                new: Some(zero.clone()),
            });
        }
    }
    for mode in [FireMode::Air, FireMode::Cartridge] {
        let Some(value) = delays.remove(mode.as_str()) else {
            continue;
        };
        let old_key = format!("shot.delay_us.{}", mode.as_str());
        if mode != live_mode {
            changes.push(ShotKeyChange {
                old_key,
                old: value,
                new_key: None,
                new: None,
            });
            continue;
        }
        if !delays.contains_key("live") && (context.keep_defaults || value != zero) {
            delays.insert("live".to_owned(), value.clone());
        }
        let new = delays.get("live").cloned().unwrap_or_else(|| zero.clone());
        changes.push(ShotKeyChange {
            old_key,
            old: value,
            new_key: Some("shot.delay_us.live".to_owned()),
            new: Some(new),
        });
    }
}

/// One moved or retired fingerprint of [`migrate_fingerprints`], for the
/// log (A10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FingerprintKeyChange {
    /// The former key, for example `air`.
    pub old_key: String,
    /// The new key: `live`, or `retired.<fire_mode>` for a template that
    /// is kept and not used.
    pub new_key: String,
}

/// Converts the former fingerprints of one equipment profile
/// (`fingerprints_json`: one template per fire mode `dry`, `air`,
/// `cartridge`) to one template per fire kind (FR-SHOT-005, design
/// decision 6), in place:
///
/// - `dry` keeps its template.
/// - `live` takes the template of `live_fire_mode` (the fire mode of the
///   gun type of the profile), else the template of the other live fire
///   mode.
/// - A template that does not move goes to `retired.<fire_mode>`. It is
///   kept and not used.
///
/// A document that has `live` already keeps it and retires the former live
/// templates. A document without `air` and `cartridge` does not change.
pub fn migrate_fingerprints(
    document: &mut Value,
    live_fire_mode: FireMode,
) -> Vec<FingerprintKeyChange> {
    let mut changes = Vec::new();
    let Some(prints) = document.as_object_mut() else {
        return changes;
    };
    let first = match live_fire_mode {
        FireMode::Cartridge => FireMode::Cartridge,
        FireMode::Air | FireMode::Dry => FireMode::Air,
    };
    let second = if first == FireMode::Air {
        FireMode::Cartridge
    } else {
        FireMode::Air
    };
    for mode in [first, second] {
        let Some(print) = prints.remove(mode.as_str()) else {
            continue;
        };
        let old_key = mode.as_str().to_owned();
        if prints.contains_key("live") {
            let retired = prints
                .entry("retired")
                .or_insert_with(|| Value::Object(Map::new()));
            if let Some(retired) = retired.as_object_mut() {
                retired.insert(old_key.clone(), print);
            }
            changes.push(FingerprintKeyChange {
                new_key: format!("retired.{old_key}"),
                old_key,
            });
        } else {
            prints.insert("live".to_owned(), print);
            changes.push(FingerprintKeyChange {
                old_key,
                new_key: "live".to_owned(),
            });
        }
    }
    changes
}
