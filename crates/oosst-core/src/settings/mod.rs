//! The one settings schema (docs/14 §6, appendix A, AGENTS.md A3).
//!
//! Every setting is a field of [`Settings`]. **Defaults are defined only
//! here.** Ranges, enums and metadata (`x-scope`, `x-apply`) are attributes on
//! the fields, so the generated JSON Schema is the single source for the
//! station, the UI and the appendix-A consistency check (`cargo xtask ci`).
//!
//! - `x-scope`: `app`, `equip`, `calib`, `session` or `client` (appendix A).
//!   Set on a group and inherited by its leaves unless a leaf overrides it.
//! - `x-apply`: `live` or `restart`, inherited the same way.
//! - `x-oosst-level`: `basic` or `advanced` (FR-UI-008). Set `basic` on a
//!   leaf; [`Settings::schema`] writes `advanced` on each other leaf, so each
//!   leaf node of the generated schema has a level. A group has no level.
//! - `x-leaf`: an object value treated as one setting (not flattened).
//! - `x-oosst-gate`: the decision code (G1 to G7) of a `shot.gates` switch.
//! - `x-odd`: integer values must be odd.
//! - `x-oosst-unit: "pct_width"`: the value is in % of the image width. The
//!   UI shows the unit and the px value of the active camera mode
//!   (FR-DET-001, FR-DET-002, FR-DET-008).
//! - `x-format: "color-hex"`: `#rrggbb`.
//! - `x-format: "lan-host"`: an IPv4 address or a host name, without a port.
//! - `x-format: "id"`: an id of lower-case letters, digits and `_`.
//!
//! Layering (defaults → app → equipment → calibration → session): the
//! station applies the app and equipment layers (FR-PRO-002).
//! [`Settings::split_patch`] sends each key of a patch to the layer of its
//! scope, and [`Settings::apply_patch`] is the validated building block.

mod analysis;
mod detection;
mod devices;
mod migrate;
mod migrate_defaults;
mod migrate_units;
mod recover;
mod sensors;
mod shot;
mod sources;
mod tools;
mod validate;
pub use sources::SettingSource;

pub use analysis::*;
pub use detection::*;
pub use devices::*;
pub use migrate::{
    migrate_fingerprints, migrate_shot, FingerprintKeyChange, MigrateContext, ShotKeyChange,
};
pub use migrate_defaults::{drop_former_defaults, DroppedDefault};
pub use migrate_units::{migrate_units, UnitContext, UnitKeyChange, REFERENCE_WIDTH_PX};
pub use recover::UsablePatch;
pub use sensors::*;
pub use shot::*;
pub use tools::*;
use validate::validate_node;
pub use validate::{parse_client_value, validate_value};

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};
use std::borrow::Cow;

/// Root of all station, equipment, calibration, session and client settings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub station: StationSettings,
    pub network: NetworkSettings,
    pub camera: CameraSettings,
    pub orientation: OrientationSettings,
    pub calibration: CalibrationSettings,
    pub lens: LensSettings,
    pub detector: DetectorSettings,
    pub d1: D1Settings,
    pub d2: D2Settings,
    pub d3: D3Settings,
    pub gate: GateSettings,
    pub tracking: TrackingSettings,
    pub kf: KalmanSettings,
    pub trace: TraceSettings,
    pub audio: AudioSettings,
    pub shot: ShotSettings,
    /// Audio-to-video offset added to every onset (docs/09 §6), µs.
    #[schemars(
        range(min = -200_000, max = 200_000),
        extend("x-scope" = "calib", "x-apply" = "live")
    )]
    pub av_offset_us: i32,
    pub metrics: MetricsSettings,
    pub analysis: AnalysisSettings,
    pub session: SessionSettings,
    pub live: LiveSettings,
    pub display: DisplaySettings,
    pub preview: PreviewSettings,
    pub ui: UiSettings,
    pub storage: StorageSettings,
    pub sensors: SensorSettings,
    pub coach: CoachSettings,
    pub tools: ToolsSettings,
}

/// One flattened setting, as listed in appendix A.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SettingLeaf {
    /// Dotted key, for example `d1.threshold`.
    pub key: String,
    pub scope: String,
    pub apply: String,
    /// `basic` or `advanced` (FR-UI-008): the simple mode of the UI shows
    /// only the basic settings.
    pub level: String,
    pub default: Value,
}

/// Errors from settings validation, one message per violation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsError(pub Vec<String>);

impl std::fmt::Display for SettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.join("; "))
    }
}

impl std::error::Error for SettingsError {}

impl Settings {
    /// The JSON Schema served at `/api/v1/settings/schema` (docs/17 §4.2).
    pub fn schema() -> Value {
        Self::schema_once().clone()
    }

    /// The schema without a copy. It is generated once: the UI validates
    /// the display settings for each drawn frame, and one generation takes
    /// longer than the frame itself (NFR-PERF-005).
    fn schema_once() -> &'static Value {
        static SCHEMA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
        SCHEMA.get_or_init(|| {
            let mut schema = Value::from(schemars::schema_for!(Settings));
            mark_levels(&mut schema);
            schema
        })
    }

    /// Validates `value` (a complete settings document) against the schema.
    pub fn validate_json(value: &Value) -> Result<(), SettingsError> {
        let errors = validate_value(Self::schema_once(), value);
        if errors.is_empty() {
            Ok(())
        } else {
            Err(SettingsError(errors))
        }
    }

    /// Applies an RFC 7386 merge patch, validates the result against the
    /// schema and returns the new settings. `null` resets a key to its
    /// default. `self` is unchanged on error (docs/14 §6: nothing is
    /// silently ignored, invalid updates change nothing).
    pub fn apply_patch(&self, patch: &Value) -> Result<Settings, SettingsError> {
        let mut document = serde_json::to_value(self)
            .map_err(|e| SettingsError(vec![format!("serialize: {e}")]))?;
        merge_patch(&mut document, patch);
        replace_former_names(&mut document);
        // The schema check comes before the parse, so the error names each
        // refused setting. A key that `null` removed gets its default in the
        // parse, so the check of the complete document follows.
        let document = validate::checked(Self::schema_once(), document).map_err(SettingsError)?;
        let candidate: Settings =
            serde_json::from_value(document).map_err(|e| SettingsError(vec![e.to_string()]))?;
        let canonical = serde_json::to_value(&candidate)
            .map_err(|e| SettingsError(vec![format!("serialize: {e}")]))?;
        Self::validate_json(&canonical)?;
        // A stored document from before this rule stays changeable.
        if self.check_ranges().is_ok() {
            candidate.check_ranges()?;
        }
        Ok(candidate)
    }

    /// The rules between two settings, which the schema cannot express. A
    /// smallest disc above the largest one refuses each disc.
    fn check_ranges(&self) -> Result<(), SettingsError> {
        if self.d1.r_min_pct > self.d1.r_max_pct {
            return Err(SettingsError(vec![format!(
                "`d1.r_min_pct` ({}) must not be above `d1.r_max_pct` ({})",
                self.d1.r_min_pct, self.d1.r_max_pct
            )]));
        }
        Ok(())
    }

    /// Every leaf setting with its dotted key, scope, apply mode and default.
    pub fn leaves() -> Vec<SettingLeaf> {
        let schema = Self::schema_once();
        let defaults = serde_json::to_value(Settings::default()).unwrap_or(Value::Null);
        let mut leaves = Vec::new();
        walk(schema, schema, &defaults, "", None, None, &mut leaves);
        leaves
    }

    /// Splits a merge patch into the keys of `scope` (second part) and all
    /// other keys (first part). A leaf goes to the part of its scope. A
    /// `null` goes to both parts, so a reset clears every layer. A key that
    /// is not a setting goes to the first part, where validation refuses it.
    pub fn split_patch(patch: &Value, scope: &str) -> (Value, Value) {
        let Value::Object(patch) = patch else {
            return (patch.clone(), Value::Object(Map::new()));
        };
        static LEAVES: std::sync::OnceLock<Vec<SettingLeaf>> = std::sync::OnceLock::new();
        let leaves = LEAVES.get_or_init(Self::leaves);
        let (mut other, mut scoped) = (Map::new(), Map::new());
        split(leaves, scope, "", patch, &mut other, &mut scoped);
        (Value::Object(other), Value::Object(scoped))
    }

    /// The resolved JSON Schema node of the leaf `key` (for example its
    /// `minimum`, `maximum` and `description`), or `None` for an unknown key.
    pub fn leaf_schema(key: &str) -> Option<Value> {
        let root = Self::schema_once();
        leaf_node(root, key).map(|node| resolve(root, node).clone())
    }

    /// Validates one value against the schema of the leaf `key`.
    pub fn validate_leaf(key: &str, value: &Value) -> Result<(), SettingsError> {
        let root = Self::schema_once();
        let node = leaf_node(root, key)
            .ok_or_else(|| SettingsError(vec![format!("unknown setting `{key}`")]))?;
        let errors = validate_node(root, node, value, key);
        if errors.is_empty() {
            Ok(())
        } else {
            Err(SettingsError(errors))
        }
    }
}

fn split(
    leaves: &[SettingLeaf],
    scope: &str,
    prefix: &str,
    patch: &Map<String, Value>,
    other: &mut Map<String, Value>,
    scoped: &mut Map<String, Value>,
) {
    for (name, value) in patch {
        let key = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}.{name}")
        };
        let leaf = leaves.iter().find(|leaf| leaf.key == key);
        let group = format!("{key}.");
        match (leaf, value) {
            (_, Value::Null) => {
                other.insert(name.clone(), Value::Null);
                scoped.insert(name.clone(), Value::Null);
            }
            (Some(leaf), _) if leaf.scope == scope => {
                scoped.insert(name.clone(), value.clone());
            }
            (None, Value::Object(children))
                if leaves.iter().any(|leaf| leaf.key.starts_with(&group)) =>
            {
                let (mut child_other, mut child_scoped) = (Map::new(), Map::new());
                split(
                    leaves,
                    scope,
                    &key,
                    children,
                    &mut child_other,
                    &mut child_scoped,
                );
                if !child_other.is_empty() {
                    other.insert(name.clone(), Value::Object(child_other));
                }
                if !child_scoped.is_empty() {
                    scoped.insert(name.clone(), Value::Object(child_scoped));
                }
            }
            _ => {
                other.insert(name.clone(), value.clone());
            }
        }
    }
}

/// Settings keys that a former schema had (A12). A stored document can
/// still have them; [`strip_retired`] removes them before the parse, so the
/// other values of the document stay valid.
/// - `shot.velocity_lead_ms`: removed by the Q-PAR-1 decision (2026-11-27);
///   `shot.delay_us` models the click-to-exit time.
/// - `lens.k1`, `lens.focal_px` (FR-CAL-008), `d4.enabled` (FR-DET-004) and
///   `network.https` (FR-NET-007): the project owner removed these
///   requirements on 2026-12-15 (docs/21 §12, change
///   `remove-could-requirements`). Lens correction, D4 and HTTPS are off,
///   which is the behaviour of the former defaults.
/// - `calibration.scale_ema_alpha` and `calibration.reference_px`: removed on
///   2027-01-01. No part of the station read the first key, and no control
///   set the second one. A calibration version keeps its reference pixel
///   (docs/10 §4.3).
pub const RETIRED_KEYS: &[&str] = &[
    "shot.velocity_lead_ms",
    "lens.k1",
    "lens.focal_px",
    "d4.enabled",
    "network.https",
    "calibration.scale_ema_alpha",
    "calibration.reference_px",
];

/// Settings groups that a former schema had (A12). [`strip_retired`]
/// removes such a group when it is empty after the removal of its retired
/// keys.
const RETIRED_GROUPS: &[&str] = &["d4"];

/// Removes each [`RETIRED_KEYS`] key from a settings document (or patch)
/// and returns the removed keys with their values, in the list order. The
/// caller logs them (A10). A [`RETIRED_GROUPS`] group that is empty after
/// this is removed too; it is not a key, so it is not returned.
pub fn strip_retired(document: &mut Value) -> Vec<(String, Value)> {
    let mut removed = Vec::new();
    for key in RETIRED_KEYS {
        let Some((parent, last)) = key.rsplit_once('.') else {
            continue;
        };
        let pointer = format!("/{}", parent.replace('.', "/"));
        if let Some(value) = document
            .pointer_mut(&pointer)
            .and_then(Value::as_object_mut)
            .and_then(|object| object.remove(last))
        {
            removed.push(((*key).to_owned(), value));
        }
    }
    if let Value::Object(root) = document {
        for group in RETIRED_GROUPS {
            if root
                .get(*group)
                .and_then(Value::as_object)
                .is_some_and(Map::is_empty)
            {
                root.remove(*group);
            }
        }
    }
    removed
}

/// Replaces the setting values that a former schema permitted (A12). A
/// stored document can still have them; call this before the parse, as
/// [`strip_retired`]. Returns each changed key with its old and its new
/// value, in document order. The caller logs them (A10).
/// - `D4` of `detector.primary`: FR-DET-004 is removed (docs/21 §12). The
///   value becomes the schema default of `detector.primary`, because the
///   station never built D4 and a single-detector run without a detector
///   finds nothing.
/// - `D4` of `detector.consensus_set`: removed from the set. A set that is
///   empty after this becomes the schema default of the set.
pub fn migrate_retired_values(document: &mut Value) -> Vec<(String, Value, Value)> {
    let mut migrated = Vec::new();
    let Some(detector) = document.get_mut("detector").and_then(Value::as_object_mut) else {
        return migrated;
    };
    // Serialising a plain struct of enums and sets cannot fail.
    let defaults = serde_json::to_value(DetectorSettings::default()).unwrap_or(Value::Null);
    if let Some(primary) = detector.get_mut("primary") {
        if primary.as_str() == Some(RETIRED_DETECTOR) {
            let new = defaults["primary"].clone();
            migrated.push((
                "detector.primary".to_owned(),
                std::mem::replace(primary, new.clone()),
                new,
            ));
        }
    }
    if let Some(Value::Array(set)) = detector.get_mut("consensus_set") {
        if set.iter().any(|id| id.as_str() == Some(RETIRED_DETECTOR)) {
            let old = Value::Array(set.clone());
            set.retain(|id| id.as_str() != Some(RETIRED_DETECTOR));
            if set.is_empty() {
                if let Value::Array(default_set) = &defaults["consensus_set"] {
                    set.clone_from(default_set);
                }
            }
            migrated.push((
                "detector.consensus_set".to_owned(),
                old,
                Value::Array(set.clone()),
            ));
        }
    }
    migrated
}

/// The detector id that a former schema permitted (FR-DET-004, removed).
const RETIRED_DETECTOR: &str = "D4";

/// Writes a value of a former schema with its current name, as the parse of
/// the type does: the removed `classic` trace colours (FR-PAR-002) and the
/// view-setting value `all`. The schema has only the current names, so a
/// stored document with a former name loads (A12).
fn replace_former_names(document: &mut Value) {
    let Some(display) = document.get_mut("display") else {
        return;
    };
    if let Some(preset) = display.get_mut("trace_color_preset") {
        if preset
            .as_str()
            .is_some_and(TraceColorPreset::is_removed_classic)
        {
            *preset = serde_json::json!(TraceColorPreset::OosstDefault);
        }
    }
    if let Some(shots) = display.get_mut("show_shots") {
        if shots == "all" {
            *shots = serde_json::json!(ShowShots::Session);
        }
    }
}

/// Applies an RFC 7386 merge patch to `target` without validation. An
/// object patch on a value that is not an object starts from an empty
/// object, so the patch leaves no `null` members.
pub fn merge_patch(target: &mut Value, patch: &Value) {
    let Value::Object(patch) = patch else {
        *target = patch.clone();
        return;
    };
    if !target.is_object() {
        *target = Value::Object(Map::new());
    }
    if let Value::Object(target) = target {
        for (key, value) in patch {
            if value.is_null() {
                target.remove(key);
            } else {
                merge_patch(target.entry(key.clone()).or_insert(Value::Null), value);
            }
        }
    }
}

/// Resolves a local `$ref` (`#/$defs/Name`) against the root schema.
/// The schema node of the leaf `key`, not resolved.
fn leaf_node<'a>(root: &'a Value, key: &str) -> Option<&'a Value> {
    let mut node = root;
    for part in key.split('.') {
        node = resolve(root, node).get("properties")?.get(part)?;
    }
    Some(node)
}

pub(crate) fn resolve<'a>(root: &'a Value, node: &'a Value) -> &'a Value {
    match node.get("$ref").and_then(Value::as_str) {
        Some(reference) => reference
            .strip_prefix("#/$defs/")
            .and_then(|name| root.get("$defs").and_then(|d| d.get(name)))
            .map_or(node, |target| resolve(root, target)),
        None => node,
    }
}

fn meta(node: &Value, resolved: &Value, key: &str) -> Option<String> {
    node.get(key)
        .or_else(|| resolved.get(key))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// The level of a leaf without an explicit `x-oosst-level` (FR-UI-008).
const DEFAULT_LEVEL: &str = "advanced";

/// Writes [`DEFAULT_LEVEL`] on each leaf node without `x-oosst-level`, so
/// the UI and the coverage tests read a level on each leaf (FR-UI-008).
fn mark_levels(root: &mut Value) {
    let mut pointers = Vec::new();
    leaf_pointers(root, String::new(), &mut pointers);
    for pointer in pointers {
        if let Some(Value::Object(node)) = root.pointer_mut(&pointer) {
            node.entry("x-oosst-level")
                .or_insert_with(|| Value::from(DEFAULT_LEVEL));
        }
    }
}

/// The JSON pointer of the node that `pointer` refers to, after each `$ref`.
fn target_pointer(root: &Value, pointer: &str) -> String {
    match root
        .pointer(pointer)
        .and_then(|node| node.get("$ref"))
        .and_then(Value::as_str)
        .and_then(|reference| reference.strip_prefix('#'))
    {
        Some(target) if target != pointer => target_pointer(root, target),
        _ => pointer.to_owned(),
    }
}

/// The JSON pointers of the leaf nodes (not resolved), in the walk order of
/// [`Settings::leaves`]. A leaf of a shared `$defs` type has one pointer for
/// each use.
fn leaf_pointers(root: &Value, pointer: String, out: &mut Vec<String>) {
    let Some(node) = root.pointer(&pointer) else {
        return;
    };
    let target = target_pointer(root, &pointer);
    let resolved = root.pointer(&target).unwrap_or(node);
    let is_leaf_object =
        node.get("x-leaf").or_else(|| resolved.get("x-leaf")) == Some(&Value::Bool(true));
    match resolved.get("properties").and_then(Value::as_object) {
        Some(properties) if !is_leaf_object => {
            for name in properties.keys() {
                let part = name.replace('~', "~0").replace('/', "~1");
                leaf_pointers(root, format!("{target}/properties/{part}"), out);
            }
        }
        _ => out.push(pointer),
    }
}

fn walk(
    root: &Value,
    node: &Value,
    defaults: &Value,
    prefix: &str,
    scope: Option<String>,
    apply: Option<String>,
    out: &mut Vec<SettingLeaf>,
) {
    let resolved = resolve(root, node);
    let scope = meta(node, resolved, "x-scope").or(scope);
    let apply = meta(node, resolved, "x-apply").or(apply);
    let is_leaf_object =
        node.get("x-leaf").or_else(|| resolved.get("x-leaf")) == Some(&Value::Bool(true));
    match resolved.get("properties").and_then(Value::as_object) {
        Some(properties) if !is_leaf_object => {
            for (name, child) in properties {
                let key = if prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{prefix}.{name}")
                };
                let child_default = defaults.get(name).cloned().unwrap_or(Value::Null);
                walk(
                    root,
                    child,
                    &child_default,
                    &key,
                    scope.clone(),
                    apply.clone(),
                    out,
                );
            }
        }
        _ => out.push(SettingLeaf {
            key: prefix.to_owned(),
            scope: scope.unwrap_or_default(),
            apply: apply.unwrap_or_default(),
            level: meta(node, resolved, "x-oosst-level").unwrap_or_default(),
            default: defaults.clone(),
        }),
    }
}

/// An integer setting that may also be `"auto"` (appendix A `int/auto`).
/// The range is part of the type so it reaches both the schema and
/// deserialization.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AutoOr<const MIN: u32, const MAX: u32> {
    #[default]
    Auto,
    Value(u32),
}

impl<const MIN: u32, const MAX: u32> Serialize for AutoOr<MIN, MAX> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Auto => serializer.serialize_str("auto"),
            Self::Value(value) => serializer.serialize_u32(*value),
        }
    }
}

impl<'de, const MIN: u32, const MAX: u32> Deserialize<'de> for AutoOr<MIN, MAX> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor<const MIN: u32, const MAX: u32>;
        impl<const MIN: u32, const MAX: u32> serde::de::Visitor<'_> for Visitor<MIN, MAX> {
            type Value = AutoOr<MIN, MAX>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "\"auto\" or an integer in {MIN}..={MAX}")
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                if v == "auto" {
                    Ok(AutoOr::Auto)
                } else {
                    Err(E::invalid_value(serde::de::Unexpected::Str(v), &self))
                }
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Self::Value, E> {
                match u32::try_from(v) {
                    Ok(v) if (MIN..=MAX).contains(&v) => Ok(AutoOr::Value(v)),
                    _ => Err(E::invalid_value(serde::de::Unexpected::Unsigned(v), &self)),
                }
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Self::Value, E> {
                u64::try_from(v)
                    .map_err(|_| E::invalid_value(serde::de::Unexpected::Signed(v), &self))
                    .and_then(|v| self.visit_u64(v))
            }
        }
        deserializer.deserialize_any(Visitor::<MIN, MAX>)
    }
}

impl<const MIN: u32, const MAX: u32> JsonSchema for AutoOr<MIN, MAX> {
    fn inline_schema() -> bool {
        true
    }
    fn schema_name() -> Cow<'static, str> {
        format!("AutoOr_{MIN}_{MAX}").into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        schemars::json_schema!({
            "anyOf": [
                { "const": "auto" },
                { "type": "integer", "minimum": MIN, "maximum": MAX }
            ]
        })
    }
}

#[cfg(test)]
mod tests;
