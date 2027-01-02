//! Settings file export and import (FR-SET-011, docs/16 §7, docs/17 §4.2).
//!
//! - `GET /api/v1/settings/export[?equipment=true]`: one JSON file with the
//!   app settings layer, the custom and imported presets and, on request,
//!   the equipment profiles. No camera device settings and no pairing data.
//! - `POST /api/v1/settings/import[?dry_run=true]`: validates the whole file
//!   first. A file with a problem changes nothing (400 `invalid_args`, every
//!   problem in `details.problems`). A valid file replaces the app settings
//!   layer and adds the presets and profiles that are not stored yet.

use crate::history::equipment::EquipmentPatch;
use crate::history::mode_presets::NewPreset;
use crate::history::shooters::NAME_MAX;
use crate::shooters_api::{blocking, ApiError};
use crate::{access, presets, AppState};
use axum::{
    extract::{Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Extension, Json,
};
use oosst_core::settings::Settings;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Schema id of the settings file (A12).
pub const EXPORT_SCHEMA: &str = "oosst.settings_export.v1";

/// Profile fields in the file. The id, the shooter, the sound fingerprints
/// and the timestamps belong to one computer.
const PROFILE_FIELDS: [&str; 7] = [
    "name",
    "gun_type",
    "projectile_mm",
    "notes",
    "camera",
    "detection",
    "audio",
];

/// Settings keys of one computer: the file never has them, and an import
/// keeps the current values. The A/V offset belongs to the camera and the
/// microphone (docs/09 §6.3).
const LOCAL_KEYS: [&[&str]; 3] = [
    &["camera", "device_id"],
    &["audio", "device_id"],
    &["av_offset_us"],
];

/// The settings layer without the keys of one computer.
fn portable(mut settings: Value) -> Value {
    for path in LOCAL_KEYS {
        if let Some((key, groups)) = path.split_last() {
            let group = groups
                .iter()
                .try_fold(&mut settings, |node, group| node.get_mut(*group));
            if let Some(object) = group.and_then(Value::as_object_mut) {
                object.remove(*key);
            }
        }
    }
    settings
}

/// `settings` with the local keys of `base`.
fn with_local(settings: Value, base: &Value) -> Value {
    let mut settings = portable(settings);
    for path in LOCAL_KEYS {
        let current = path.iter().fold(base, |node, key| &node[*key]).clone();
        let patch = path
            .iter()
            .rev()
            .fold(current, |value, key| json!({ *key: value }));
        // A merge patch drops `null`, and an absent device id is `null` too.
        oosst_core::settings::merge_patch(&mut settings, &patch);
    }
    settings
}

#[derive(Deserialize, Default)]
pub struct ExportQuery {
    #[serde(default)]
    equipment: bool,
}

#[derive(Deserialize, Default)]
pub struct ImportQuery {
    #[serde(default)]
    dry_run: bool,
}

/// The RFC 7386 patch that turns `old` into `new`.
pub fn merge_diff(old: &Value, new: &Value) -> Value {
    match (old, new) {
        (Value::Object(old), Value::Object(new)) => {
            let mut out = Map::new();
            for (key, value) in new {
                match old.get(key) {
                    Some(previous) if previous == value => {}
                    Some(previous) if previous.is_object() && value.is_object() => {
                        out.insert(key.clone(), merge_diff(previous, value));
                    }
                    _ => {
                        out.insert(key.clone(), value.clone());
                    }
                }
            }
            for key in old.keys() {
                if !new.contains_key(key) {
                    out.insert(key.clone(), Value::Null);
                }
            }
            Value::Object(out)
        }
        _ => new.clone(),
    }
}

/// Dotted keys of the leaves of a merge patch, sorted.
pub fn patch_keys(patch: &Value) -> Vec<String> {
    fn walk(prefix: &str, value: &Value, out: &mut BTreeSet<String>) {
        match value {
            Value::Object(map) if !map.is_empty() => {
                for (key, child) in map {
                    let path = if prefix.is_empty() {
                        key.clone()
                    } else {
                        format!("{prefix}.{key}")
                    };
                    walk(&path, child, out);
                }
            }
            _ if !prefix.is_empty() => {
                out.insert(prefix.to_owned());
            }
            _ => {}
        }
    }
    let mut out = BTreeSet::new();
    walk("", patch, &mut out);
    out.into_iter().collect()
}

/// The fields of a profile row that go into the file.
fn profile_fields(row: &Value) -> Value {
    let mut out = Map::new();
    for key in PROFILE_FIELDS {
        out.insert(key.to_owned(), row.get(key).cloned().unwrap_or(Value::Null));
    }
    // The microphone of a profile stays on its computer, as `LOCAL_KEYS`.
    if let Some(audio) = out.get_mut("audio") {
        *audio = portable(audio.take());
    }
    Value::Object(out)
}

/// The [`profile_fields`] of `row` with the settings of this version. An
/// older station can have stored a former key, and it stays in the row
/// until the next change of the profile (A12).
fn migrated_profile(source: &str, row: &Value, image_width: Option<u32>) -> Value {
    let mut fields = profile_fields(row);
    let gun_type = fields["gun_type"]
        .as_str()
        .and_then(oosst_core::audio::GunType::parse);
    let shot = oosst_core::settings::MigrateContext {
        source_fire_mode: oosst_core::audio::FireMode::Dry,
        live_fire_mode: oosst_core::audio::GunType::live_fire_mode_of(gun_type),
        keep_defaults: false,
    };
    // FR-DET-008: the width of the camera mode of the profile, else of the
    // saved camera mode, converts its former px detection settings.
    let units = oosst_core::settings::UnitContext {
        image_width: fields
            .pointer("/camera/mode/width")
            .and_then(Value::as_u64)
            .and_then(|width| u32::try_from(width).ok())
            .or(image_width),
        keep_defaults: false,
    };
    for part in ["detection", "audio"] {
        let layer = &mut fields[part];
        if layer.is_object() {
            crate::app_settings::migrate_shot_logged(source, layer, shot);
            crate::app_settings::migrate_units_logged(source, layer, units);
            crate::app_settings::log_retired(source, layer);
        }
    }
    fields
}

/// `name` without the endings ` (imported)` and ` (imported 2)` that an
/// import gave it, also several of them.
fn original_name(mut name: &str) -> &str {
    loop {
        let Some((start, end)) = name.rsplit_once(" (imported") else {
            return name;
        };
        let Some(number) = end.strip_suffix(')') else {
            return name;
        };
        let counted = number
            .strip_prefix(' ')
            .is_some_and(|digits| digits.parse::<usize>().is_ok());
        if start.is_empty() || !(number.is_empty() || counted) {
            return name;
        }
        name = start;
    }
}

/// `name` with the ending of import number `count`, in the length limit.
fn imported_name(name: &str, count: usize) -> String {
    let suffix = match count {
        1 => " (imported)".to_owned(),
        _ => format!(" (imported {count})"),
    };
    let keep = NAME_MAX.saturating_sub(suffix.chars().count());
    let short: String = name.chars().take(keep).collect();
    format!("{}{suffix}", short.trim_end())
}

/// True when one of the names is an import of the other one. An import cuts
/// a long name to make room for its ending.
fn same_original(a: &str, b: &str) -> bool {
    let cut = |short: &str, long: &str| {
        let start = original_name(short);
        start != short
            && start.chars().count() + SUFFIX_MAX >= NAME_MAX
            && original_name(long).starts_with(start)
    };
    original_name(a) == original_name(b) || cut(a, b) || cut(b, a)
}

/// The most characters of an ending that [`same_original`] expects.
const SUFFIX_MAX: usize = " (imported 9999) ".len();

/// The stored profiles, for the search of a copy and of a free name. Each
/// search is fast, also in a file with thousands of profiles.
struct StoredProfiles {
    /// The names of the profiles with the same values.
    by_values: BTreeMap<String, Vec<String>>,
    names: BTreeSet<String>,
    /// The names of the file that do not change.
    kept: BTreeSet<String>,
    /// The next number to try for an original name.
    next: BTreeMap<String, usize>,
}

impl StoredProfiles {
    fn new(stored: &[Value]) -> Self {
        let mut by_values: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut names = BTreeSet::new();
        for row in stored {
            let name = row["name"].as_str().unwrap_or_default();
            by_values
                .entry(values_text(row))
                .or_default()
                .push(name.to_owned());
            names.insert(name.to_owned());
        }
        Self {
            by_values,
            names,
            kept: BTreeSet::new(),
            next: BTreeMap::new(),
        }
    }

    /// True when a stored profile has the same values and the same original
    /// name. So `X (imported)` is a copy of `X`. Without this rule, each
    /// export and import between two stations adds all copies again.
    fn has_copy(&self, fields: &Value) -> bool {
        let name = fields["name"].as_str().unwrap_or_default();
        self.by_values
            .get(&values_text(fields))
            .is_some_and(|names| names.iter().any(|stored| same_original(stored, name)))
    }

    /// The name that a profile of the file gets when a stored profile with
    /// other values has its name: `X (imported)`, then `X (imported 2)`.
    /// `None` keeps the name.
    fn new_name(&mut self, name: &str) -> Option<String> {
        if !self.names.contains(name) {
            self.kept.insert(name.to_owned());
            return None;
        }
        let original = original_name(name);
        let count = self.next.entry(original.to_owned()).or_insert(1);
        loop {
            let candidate = imported_name(original, *count);
            *count += 1;
            if !self.kept.contains(&candidate) && self.names.insert(candidate.clone()) {
                return Some(candidate);
            }
        }
    }
}

/// The values of a profile without its name, as a text to compare.
fn values_text(fields: &Value) -> String {
    let mut fields = fields.clone();
    if let Some(object) = fields.as_object_mut() {
        object.remove("name");
    }
    fields.to_string()
}

/// A preset document without its id, for the duplicate check.
fn without_id(mut document: Value) -> Value {
    if let Some(object) = document.as_object_mut() {
        object.remove("id");
    }
    document
}

fn now_utc() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or_default();
    crate::history::utc_from_unix_ms(ms)
}

async fn stored_presets(state: &AppState) -> Result<Vec<Value>, ApiError> {
    let Some(history) = state.history.clone() else {
        return Ok(Vec::new());
    };
    blocking(move || history.mode_presets()).await
}

async fn stored_profiles(state: &AppState) -> Result<Vec<Value>, ApiError> {
    let Some(history) = state.history.clone() else {
        return Ok(Vec::new());
    };
    blocking(move || history.equipment_list()).await
}

/// `GET /api/v1/settings/export` (FR-SET-011).
pub async fn export(
    State(state): State<AppState>,
    Query(query): Query<ExportQuery>,
) -> Result<Response, ApiError> {
    let presets: Vec<Value> = stored_presets(&state)
        .await?
        .into_iter()
        .map(|row| row["preset"].clone())
        .collect();
    let mut file = json!({
        "schema": EXPORT_SCHEMA,
        "core_version": oosst_core::VERSION,
        "exported_utc": now_utc(),
        // Only the changed values: an import into a later version takes its defaults.
        "changes_only": true,
        "settings": portable(
            crate::app_settings::changed_values(&state.app_settings.base()).unwrap_or(Value::Null),
        ),
        "presets": presets,
    });
    if query.equipment {
        let profiles: Vec<Value> = stored_profiles(&state)
            .await?
            .iter()
            .map(profile_fields)
            .collect();
        file["equipment"] = Value::Array(profiles);
    }
    Ok((
        [(
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"oosst-settings.json\"",
        )],
        Json(file),
    )
        .into_response())
}

/// What a valid file adds.
struct Plan {
    diff: Value,
    presets: Vec<NewPreset>,
    preset_skip: usize,
    profiles: Vec<EquipmentPatch>,
    profile_skip: usize,
}

fn refused(problems: Vec<String>) -> ApiError {
    let mut error = ApiError::new(
        StatusCode::BAD_REQUEST,
        "invalid_args",
        format!("The settings file has {} problem(s)", problems.len()),
    );
    error.details = json!({ "problems": problems });
    error
}

/// The items of the list `key`. A file without the list has none. Another
/// value is a problem, because the import would ignore it without a message.
fn list<'a>(file: &'a Value, key: &str, problems: &mut Vec<String>) -> &'a [Value] {
    match &file[key] {
        Value::Array(items) => items,
        Value::Null => &[],
        _ => {
            problems.push(format!("{key}: must be a list"));
            &[]
        }
    }
}

/// Validates the whole file; collects every problem (design decision 3).
fn plan(
    file: &Value,
    base: &Settings,
    presets_stored: &[Value],
    profiles_stored: &[Value],
    live_fire_mode: oosst_core::audio::FireMode,
    image_width: Option<u32>,
) -> Result<Plan, Vec<String>> {
    let mut problems = Vec::new();
    if file["schema"].as_str() != Some(EXPORT_SCHEMA) {
        problems.push(format!(
            "schema: expected `{EXPORT_SCHEMA}`, found {}",
            file["schema"]
        ));
    }
    let base_value = serde_json::to_value(base).unwrap_or(Value::Null);
    let diff = match file.get("settings") {
        Some(settings @ Value::Object(_)) => {
            // The file is a full layer over the defaults (forward compatible).
            let mut settings = settings.clone();
            // A file of 0.8.6 or older has each value, also the former defaults.
            if file["changes_only"].as_bool() != Some(true) {
                crate::app_settings::drop_former_defaults_logged("settings import", &mut settings);
            }
            // Design decision 6: an imported file takes the `dry` gate set
            // and the live delay of the current equipment profile.
            crate::app_settings::migrate_shot_logged(
                "settings import",
                &mut settings,
                oosst_core::settings::MigrateContext {
                    source_fire_mode: oosst_core::audio::FireMode::Dry,
                    live_fire_mode,
                    keep_defaults: false,
                },
            );
            // FR-DET-008: the former px detection settings convert with
            // the width of the saved camera mode.
            crate::app_settings::migrate_units_logged(
                "settings import",
                &mut settings,
                oosst_core::settings::UnitContext {
                    image_width,
                    keep_defaults: false,
                },
            );
            crate::app_settings::log_retired("settings import", &mut settings);
            match Settings::default().apply_patch(&with_local(settings, &base_value)) {
                Ok(next) => merge_diff(
                    &base_value,
                    &serde_json::to_value(next).unwrap_or(Value::Null),
                ),
                Err(error) => {
                    problems.extend(error.0.into_iter().map(|text| format!("settings: {text}")));
                    json!({})
                }
            }
        }
        _ => {
            problems.push("settings: must be an object".to_owned());
            json!({})
        }
    };
    // A file can have the same item two times. Only the first one is new.
    let mut known: BTreeSet<String> = presets_stored
        .iter()
        .map(|row| without_id(row["preset"].clone()).to_string())
        .collect();
    let mut presets_new = Vec::new();
    let mut preset_skip = 0;
    for (index, document) in list(file, "presets", &mut problems).iter().enumerate() {
        let id = presets::custom_id();
        match presets::checked(document.clone(), &id) {
            Ok((preset, text)) => {
                let canonical = without_id(serde_json::from_str(&text).unwrap_or(Value::Null));
                if !known.insert(canonical.to_string()) {
                    preset_skip += 1;
                } else {
                    presets_new.push(NewPreset {
                        id,
                        name: preset.name,
                        source: "imported",
                        json: text,
                    });
                }
            }
            Err(error) => problems.push(format!("presets[{index}]: {error}")),
        }
    }
    let mut profiles = Vec::new();
    let mut in_file: BTreeSet<String> = BTreeSet::new();
    let mut profile_skip = 0;
    let stored_fields: Vec<Value> = profiles_stored
        .iter()
        .map(|row| migrated_profile("stored profile", row, image_width))
        .collect();
    let mut stored = StoredProfiles::new(&stored_fields);
    for (index, item) in list(file, "equipment", &mut problems).iter().enumerate() {
        let mut fields = migrated_profile("settings import", item, image_width);
        if stored.has_copy(&fields) || !in_file.insert(fields.to_string()) {
            profile_skip += 1;
            continue;
        }
        if let Some(name) = stored.new_name(fields["name"].as_str().unwrap_or_default()) {
            fields["name"] = json!(name);
        }
        let mut object = fields.as_object().cloned().unwrap_or_default();
        object.retain(|_, value| !value.is_null());
        match serde_json::from_value::<EquipmentPatch>(Value::Object(object))
            .map_err(|error| error.to_string())
            .and_then(|patch| patch.validate(true).map_err(|invalid| invalid.message))
        {
            Ok(patch) => profiles.push(patch),
            Err(message) => problems.push(format!("equipment[{index}]: {message}")),
        }
    }
    if problems.is_empty() {
        Ok(Plan {
            diff,
            presets: presets_new,
            preset_skip,
            profiles,
            profile_skip,
        })
    } else {
        Err(problems)
    }
}

/// `POST /api/v1/settings/import` (FR-SET-011).
pub async fn import(
    State(state): State<AppState>,
    Extension(role): Extension<access::Role>,
    Query(query): Query<ImportQuery>,
    Json(file): Json<Value>,
) -> Result<Response, ApiError> {
    let presets_stored = stored_presets(&state).await?;
    let profiles_stored = stored_profiles(&state).await?;
    let base = state.app_settings.base();
    let live_fire_mode = state.audio.live_fire_mode();
    let image_width = state.camera_settings.saved_mode_width();
    // A file can have thousands of items. The web runtime does not wait (A4).
    let plan = blocking(move || {
        Ok(plan(
            &file,
            &base,
            &presets_stored,
            &profiles_stored,
            live_fire_mode,
            image_width,
        ))
    })
    .await?
    .map_err(refused)?;
    if !access::settings_patch_allowed(role, &plan.diff) {
        state.stats.role_refused();
        return Ok(access::not_allowed(
            role,
            "the network, station and storage settings",
        ));
    }
    let summary = json!({
        "changed_keys": patch_keys(&plan.diff),
        "presets": { "add": plan.presets.len(), "skip": plan.preset_skip },
        "equipment": { "add": plan.profiles.len(), "skip": plan.profile_skip },
        "dry_run": query.dry_run,
    });
    if query.dry_run {
        return Ok(Json(summary).into_response());
    }
    if (!plan.presets.is_empty() || !plan.profiles.is_empty()) && state.history.is_none() {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "unavailable",
            "History unavailable",
        ));
    }
    crate::equipment_api::replace_app_settings(&state, plan.diff)
        .await
        .map_err(|error| refused(error.0))?;
    if let Some(history) = state.history.clone() {
        for preset in plan.presets {
            history
                .writer()
                .preset_create(preset)
                .await
                .map_err(|error| {
                    tracing::error!(%error, "settings import: preset not stored");
                    ApiError::internal(error)
                })?;
        }
        for patch in plan.profiles {
            history
                .writer()
                .equipment_create(patch)
                .await
                .map_err(|error| {
                    tracing::error!(%error, "settings import: profile not stored");
                    ApiError::internal(error)
                })?;
        }
    }
    Ok(Json(summary).into_response())
}

#[cfg(test)]
#[path = "settings_transfer_tests.rs"]
mod tests;
