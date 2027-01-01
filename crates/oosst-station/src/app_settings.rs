//! Persisted station-wide settings document (docs/14 §6, appendix A).
//!
//! Holds one `oosst_core::settings::Settings` value, validated against the
//! core schema on every change and written atomically. Readers (for example
//! the vision worker) take a cheap snapshot per use; writers apply a
//! validated merge patch.
//!
//! Layers (docs/14 §6): the file holds the app layer. The current
//! equipment profile adds the equipment layer, a merge patch of `equip`
//! settings (FR-PRO-002). `current` is the effective settings.
//!
//! Transitional (until the M5 settings consolidation): camera device,
//! mode, control and calibration state still live in `camera::CameraSettings`
//! at `/api/v1/settings`; this store is exposed at `/api/v1/settings/app`.

use arc_swap::{ArcSwap, ArcSwapOption};
use oosst_core::audio::FireMode;
use oosst_core::settings::{MigrateContext, Settings, SettingsError, ShotKeyChange, UnitContext};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// On-disk schema id (A12). Version 2 has one shot gate set and a delay
/// for each fire kind (change `simple-shot-trigger`).
const FILE_SCHEMA: &str = "oosst.settings.v2";
/// The former schema id: the station reads it and converts the shot keys.
const FILE_SCHEMA_V1: &str = "oosst.settings.v1";
/// The file name of the app settings in the settings folder.
const FILE_NAME: &str = "settings.v2.json";
/// The file name of a version 1 file. The station reads it when no
/// version 2 file exists and does not change it, so an older station can
/// still use it (rollback).
const FILE_NAME_V1: &str = "settings.v1.json";
/// The context of the first conversion of a version 1 file, before the
/// library is open: the defaults of design decision 6. Also the context
/// for a layer that has no former shot keys, which does not change.
pub(crate) const PROVISIONAL: MigrateContext = MigrateContext {
    source_fire_mode: FireMode::Dry,
    live_fire_mode: FireMode::Air,
    keep_defaults: false,
};

#[derive(Serialize, Deserialize)]
struct SettingsFile {
    schema: String,
    /// True when `settings` has only the values that differ from the
    /// defaults. A file of 0.8.6 or older has no mark and has each value.
    #[serde(default)]
    changes_only: bool,
    settings: Value,
}

pub struct AppSettingsStore {
    path: PathBuf,
    /// The app layer, as stored in the file.
    base: ArcSwap<Settings>,
    /// The equipment layer (an RFC 7386 merge patch).
    equipment: ArcSwap<Value>,
    /// The effective settings: the app layer plus the equipment layer.
    current: ArcSwap<Settings>,
    /// Serialises writers; readers never take it.
    write: Mutex<()>,
    /// One transfer of the settings to the workers at a time
    /// (`equipment_api`).
    pub publish_turn: tokio::sync::Mutex<()>,
    /// Why the saved file could not be used, shown to the user (A10).
    load_error: Option<String>,
    /// The refused values of the current equipment profile (NFR-REL-022).
    refused_layer: ArcSwapOption<String>,
    /// The file is damaged and still at its path (NFR-REL-009).
    damaged: crate::stored_file::Damaged,
    /// The settings of a version 1 file, until [`Self::convert_v1`]
    /// converts them with the context of the library.
    v1_settings: Mutex<Option<Value>>,
    /// Where the next save keeps a copy of the version 1 file, when the
    /// version 2 file replaces it (the `OOSST_APP_SETTINGS_PATH` file).
    v1_copy: Mutex<Option<PathBuf>>,
    /// True when no settings file existed at the load: the first start.
    first_start: bool,
}

/// A parsed settings file.
enum Parsed {
    /// The settings, and one text for each refused value (NFR-REL-022).
    Current(Box<Settings>, Vec<String>),
    /// A version 1 file: its settings document, after the removal of the
    /// retired keys.
    V1(Value),
}

impl AppSettingsStore {
    /// Loads `settings.v2.json` of the settings folder `config_dir`, else
    /// its `settings.v1.json`, or the `OOSST_APP_SETTINGS_PATH` override.
    /// The former px detection settings convert with the width of the
    /// saved camera mode of the camera settings file (FR-DET-008).
    pub fn load_in(config_dir: &std::path::Path) -> Self {
        let fallback = std::env::var_os("OOSST_APP_SETTINGS_PATH")
            .is_none()
            .then(|| config_dir.join(FILE_NAME_V1));
        let image_width = crate::camera::saved_mode_width_in(config_dir);
        Self::load_with_fallback(default_path(config_dir), fallback, image_width)
    }

    /// Loads `path`. A missing file gives defaults; an unreadable file gives
    /// defaults plus a visible `load_error`. A file with a value that is not
    /// valid gives its other values plus a `load_error` (NFR-REL-022). The
    /// file is left untouched until the user saves a valid change. That save
    /// keeps the former file as `settings.v2.damaged.json` (NFR-REL-009).
    #[cfg(test)]
    pub fn load_from(path: PathBuf) -> Self {
        Self::load_with_fallback(path, None, None)
    }

    /// Loads `path`, else the version 1 file `fallback` when `path` does
    /// not exist. A version 1 file gets a first conversion of its shot
    /// keys with the defaults; [`Self::convert_v1`] converts it again with
    /// the context of the library. The former px detection settings
    /// convert with `image_width`, the width of the saved camera mode.
    fn load_with_fallback(
        path: PathBuf,
        fallback: Option<PathBuf>,
        image_width: Option<u32>,
    ) -> Self {
        let mut source = path.clone();
        let mut read = std::fs::read_to_string(&path);
        if let (Err(error), Some(fallback)) = (&read, fallback) {
            if error.kind() == std::io::ErrorKind::NotFound && fallback.is_file() {
                read = std::fs::read_to_string(&fallback);
                source = fallback;
            }
        }
        let mut v1_settings = None;
        let mut v1_copy = None;
        let first_start =
            matches!(&read, Err(error) if error.kind() == std::io::ErrorKind::NotFound);
        let (settings, load_error) = match read {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                (Settings::default(), None)
            }
            Err(error) => (
                Settings::default(),
                Some(format!("{}: {error}", source.display())),
            ),
            Ok(text) => match parse(&text, image_width) {
                Ok(Parsed::Current(settings, refused)) => (
                    *settings,
                    refused_text("settings file", &refused)
                        .map(|text| format!("{}: {text}", source.display())),
                ),
                Ok(Parsed::V1(document)) => {
                    let mut first = document.clone();
                    oosst_core::settings::migrate_shot(&mut first, PROVISIONAL);
                    let (settings, refused) = Settings::recover(&first);
                    v1_settings = Some(document);
                    if source == path {
                        v1_copy = Some(path.with_extension("v1.json"));
                    }
                    (
                        settings,
                        refused_text("settings file", &refused)
                            .map(|text| format!("{}: {text}", source.display())),
                    )
                }
                Err(error) => {
                    tracing::warn!(path = %source.display(), %error, "ignoring invalid settings file");
                    (
                        Settings::default(),
                        Some(format!("{}: {error}", source.display())),
                    )
                }
            },
        };
        let damaged = crate::stored_file::Damaged::new(load_error.is_some() && source == path);
        Self {
            path,
            damaged,
            base: ArcSwap::from_pointee(settings.clone()),
            equipment: ArcSwap::from_pointee(Value::Object(serde_json::Map::new())),
            current: ArcSwap::from_pointee(settings),
            write: Mutex::new(()),
            publish_turn: tokio::sync::Mutex::new(()),
            load_error,
            refused_layer: ArcSwapOption::empty(),
            v1_settings: Mutex::new(v1_settings),
            v1_copy: Mutex::new(v1_copy),
            first_start,
        }
    }

    /// True when no settings file existed at the load (the first start of
    /// the station, `--headless` provisioning).
    pub fn first_start(&self) -> bool {
        self.first_start
    }

    /// Converts the shot keys of a loaded version 1 file with `context`
    /// (design decision 6: the newest session and the current equipment
    /// profile) and logs each converted key (A10). The file does not
    /// change until the next save, which writes version 2. Without a
    /// version 1 file nothing changes.
    pub fn convert_v1(&self, context: MigrateContext) {
        let Some(mut document) = self
            .v1_settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        else {
            return;
        };
        let _guard = self
            .write
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        migrate_shot_logged("settings file", &mut document, context);
        // The load told the user about a refused value.
        let (base, _) = Settings::recover(&document);
        match base.apply_patch(&self.equipment.load()) {
            Ok(current) => {
                self.base.store(Arc::new(base));
                self.current.store(Arc::new(current));
            }
            Err(error) => {
                tracing::warn!(%error, "settings file conversion refused; the defaults of the conversion apply");
            }
        }
    }

    pub fn current(&self) -> Arc<Settings> {
        self.current.load_full()
    }

    /// The app layer without the equipment layer (FR-SET-011 export).
    pub fn base(&self) -> Arc<Settings> {
        self.base.load_full()
    }

    /// What the station did not use of the file and of the current equipment
    /// profile.
    pub fn load_error(&self) -> Option<String> {
        let layer = self.refused_layer.load_full();
        let parts = [
            self.load_error.as_deref(),
            layer.as_ref().map(|text| text.as_str()),
        ];
        let text = parts.into_iter().flatten().collect::<Vec<_>>().join(" ");
        (!text.is_empty()).then_some(text)
    }

    /// The equipment layer.
    pub fn equipment_layer(&self) -> Arc<Value> {
        self.equipment.load_full()
    }

    /// Applies a validated RFC 7386 merge patch to the app layer and
    /// persists it. Returns the effective settings. Nothing changes (in
    /// memory or on disk) when validation or the write fails.
    pub fn patch(&self, patch: &Value) -> Result<Arc<Settings>, SettingsError> {
        self.apply(patch, None)
    }

    /// Applies `app` to the app layer and, when given, replaces the
    /// equipment layer. Persists the app layer and returns the effective
    /// settings. Nothing changes when validation or the write fails.
    pub fn apply(&self, app: &Value, layer: Option<Value>) -> Result<Arc<Settings>, SettingsError> {
        let _guard = self
            .write
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let base = self.base.load().apply_patch(app)?;
        let layer = layer.map_or_else(|| self.equipment.load_full(), Arc::new);
        let next = Arc::new(base.apply_patch(&layer)?);
        self.keep_v1_copy()
            .map_err(|error| SettingsError(vec![format!("saving settings: {error}")]))?;
        self.damaged
            .set_aside(&self.path)
            .map_err(|error| SettingsError(vec![format!("saving settings: {error}")]))?;
        write_atomically(&self.path, &base)
            .map_err(|error| SettingsError(vec![format!("saving settings: {error}")]))?;
        self.base.store(Arc::new(base));
        if *layer != **self.equipment.load() {
            // The profile gets the new layer, without a refused value.
            self.refused_layer.store(None);
        }
        self.equipment.store(layer);
        self.current.store(Arc::clone(&next));
        Ok(next)
    }

    /// Before the first version 2 write over a version 1 file, keeps a
    /// copy of the version 1 file for a rollback (A12).
    fn keep_v1_copy(&self) -> Result<(), String> {
        let mut copy = self
            .v1_copy
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(target) = copy.as_ref() {
            std::fs::copy(&self.path, target).map_err(|error| error.to_string())?;
            tracing::info!(copy = %target.display(), "kept a copy of the version 1 settings file");
            *copy = None;
        }
        Ok(())
    }

    /// Replaces the equipment layer (FR-PRO-002). Returns the effective
    /// settings. Nothing changes when the layer is not valid.
    pub fn set_equipment_layer(
        &self,
        layer: Value,
        context: MigrateContext,
        image_width: Option<u32>,
    ) -> Result<Arc<Settings>, SettingsError> {
        self.replace_layer(layer, context, image_width, false)
            .map_err(SettingsError)
    }

    /// Uses the layer of a stored equipment profile (FR-PRO-002). A value
    /// that is not valid does not change the other values (NFR-REL-022):
    /// [`Self::load_error`] and the log name it.
    pub fn use_stored_layer(
        &self,
        layer: Value,
        context: MigrateContext,
        image_width: Option<u32>,
    ) -> Arc<Settings> {
        self.replace_layer(layer, context, image_width, true)
            .unwrap_or_else(|_| self.current())
    }

    /// The former shot keys of the layer are converted with `context` and
    /// logged (design decision 6). The former px detection settings convert
    /// with `image_width`, the width of the camera mode of the profile
    /// (FR-DET-008). With `partly`, the refused values do not stop the use of
    /// the other values.
    fn replace_layer(
        &self,
        mut layer: Value,
        context: MigrateContext,
        image_width: Option<u32>,
        partly: bool,
    ) -> Result<Arc<Settings>, Vec<String>> {
        let _guard = self
            .write
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        migrate_shot_logged("equipment layer", &mut layer, context);
        migrate_units_logged(
            "equipment layer",
            &mut layer,
            UnitContext {
                image_width,
                keep_defaults: false,
            },
        );
        log_retired("equipment layer", &mut layer);
        let usable = self.base.load().usable_patch(&layer);
        let refused = refused_text("equipment layer", &usable.refused);
        if refused.is_some() && !partly {
            return Err(usable.refused);
        }
        self.refused_layer
            .store(refused.map(|text| Arc::new(format!("Equipment profile: {text}"))));
        let next = Arc::new(usable.settings);
        self.equipment.store(Arc::new(usable.patch));
        self.current.store(Arc::clone(&next));
        Ok(next)
    }
}

/// Removes the retired keys of a settings document and logs each one with
/// its old value (A10, A12; `oosst_core::settings::RETIRED_KEYS`). Replaces
/// the retired values and logs each one with its old and new value
/// (`oosst_core::settings::migrate_retired_values`). Also logs the removed
/// values that the core reads as a new value.
pub(crate) fn log_retired(source: &str, document: &mut Value) {
    for (key, value) in oosst_core::settings::strip_retired(document) {
        tracing::info!(source, key, %value, "removed a retired setting");
    }
    for (key, old, new) in oosst_core::settings::migrate_retired_values(document) {
        tracing::info!(
            source,
            key,
            %old,
            %new,
            "migrated a removed setting value"
        );
    }
    log_migrated_values(source, document);
}

/// Converts the former shot keys of a settings document or merge patch
/// with `context` (core `migrate_shot`, design decision 6) and logs each
/// converted key with the old and the new value (A10).
pub(crate) fn migrate_shot_logged(source: &str, document: &mut Value, context: MigrateContext) {
    let changes = oosst_core::settings::migrate_shot(document, context);
    log_shot_changes(source, &changes);
}

/// Converts the former px detection settings of a settings document or
/// merge patch to % of the image width with `context` (core
/// `migrate_units`, FR-DET-008) and logs each converted key with the old
/// and the new value (A10).
pub(crate) fn migrate_units_logged(source: &str, document: &mut Value, context: UnitContext) {
    for change in oosst_core::settings::migrate_units(document, context) {
        tracing::info!(
            source,
            old_key = %change.old_key,
            old = %change.old,
            new_key = %change.new_key,
            new = %change.new,
            width_px = change.width_px,
            "converted a detection setting to % of the image width"
        );
    }
}

/// Removes the former defaults of a complete settings document of 0.8.6
/// or older, so that the new defaults apply (core `drop_former_defaults`),
/// and logs each removed key (A10).
pub(crate) fn drop_former_defaults_logged(source: &str, document: &mut Value) {
    for dropped in oosst_core::settings::drop_former_defaults(document) {
        tracing::info!(
            source,
            key = %dropped.key,
            old = %dropped.old,
            new = %dropped.new,
            "a former default changed to the new default"
        );
    }
}

/// The merge patch from the defaults to `settings`. Only these values are
/// stored, so that a new default of a later version applies to each
/// setting that the user did not change.
pub(crate) fn changed_values(settings: &Settings) -> serde_json::Result<Value> {
    Ok(crate::settings_transfer::merge_diff(
        &serde_json::to_value(Settings::default())?,
        &serde_json::to_value(settings)?,
    ))
}

fn log_shot_changes(source: &str, changes: &[ShotKeyChange]) {
    for change in changes {
        let new_key = change.new_key.as_deref().unwrap_or("none");
        let new = change
            .new
            .as_ref()
            .map_or_else(|| "not used".to_owned(), Value::to_string);
        tracing::info!(
            source,
            old_key = %change.old_key,
            old = %change.old,
            new_key,
            new = %new,
            "converted a shot setting"
        );
    }
}

/// Parses a stored complete settings document, for example the snapshot
/// `session.settings_json`, after the conversion of its former shot keys
/// with `context`, of its former px detection settings with
/// `image_width` (the image width of the session calibration), and the
/// migration of [`log_retired`] (A12). Returns `None` when the text is not
/// a valid settings document.
pub(crate) fn stored_settings(
    source: &str,
    text: &str,
    context: MigrateContext,
    image_width: Option<u32>,
) -> Option<Settings> {
    let mut document: Value = serde_json::from_str(text).ok()?;
    migrate_shot_logged(source, &mut document, context);
    migrate_units_logged(
        source,
        &mut document,
        UnitContext {
            image_width,
            keep_defaults: context.keep_defaults,
        },
    );
    log_retired(source, &mut document);
    serde_json::from_value(document).ok()
}

/// Logs a stored value of the removed `classic` trace colour preset. The
/// core is pure and reads the value as `oosst_default` without a log
/// (FR-PAR-002, docs/21 Q-UX-2, A10). The next save writes no `classic`.
fn log_migrated_values(source: &str, document: &Value) {
    let key = "display.trace_color_preset";
    if let Some(old) = document
        .pointer("/display/trace_color_preset")
        .and_then(Value::as_str)
        .filter(|value| oosst_core::settings::TraceColorPreset::is_removed_classic(value))
    {
        tracing::info!(
            source,
            key,
            old,
            new = "oosst_default",
            "migrated a removed setting value"
        );
    }
}

/// Logs each refused value of a stored document (A10) and gives them as one
/// text (NFR-REL-022).
fn refused_text(source: &str, refused: &[String]) -> Option<String> {
    for reason in refused {
        tracing::warn!(source, %reason, "refused a stored setting");
    }
    (!refused.is_empty()).then(|| refused.join("; "))
}

fn parse(text: &str, image_width: Option<u32>) -> Result<Parsed, String> {
    let mut file: SettingsFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    log_retired("settings file", &mut file.settings);
    if !file.changes_only {
        drop_former_defaults_logged("settings file", &mut file.settings);
    }
    migrate_units_logged(
        "settings file",
        &mut file.settings,
        UnitContext {
            image_width,
            keep_defaults: false,
        },
    );
    match file.schema.as_str() {
        // A stored document is a patch over the defaults, so keys added in
        // a newer schema version get their defaults (forward-compatible
        // reads).
        FILE_SCHEMA => {
            let (settings, refused) = Settings::recover(&file.settings);
            Ok(Parsed::Current(Box::new(settings), refused))
        }
        FILE_SCHEMA_V1 => Ok(Parsed::V1(file.settings)),
        other => Err(format!(
            "unsupported settings schema `{other}` (expected `{FILE_SCHEMA}`)"
        )),
    }
}

fn write_atomically(path: &Path, settings: &Settings) -> Result<(), String> {
    let file = SettingsFile {
        schema: FILE_SCHEMA.to_owned(),
        changes_only: true,
        settings: changed_values(settings).map_err(|e| e.to_string())?,
    };
    let text = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
    crate::stored_file::replace(path, text.as_bytes(), crate::stored_file::Access::Default)
        .map_err(|e| e.to_string())
}

fn default_path(config_dir: &std::path::Path) -> PathBuf {
    if let Some(path) = std::env::var_os("OOSST_APP_SETTINGS_PATH") {
        return PathBuf::from(path);
    }
    config_dir.join(FILE_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!("oosst-app-settings-{}", uuid::Uuid::now_v7()))
            .join(name)
    }

    #[test]
    fn fr_set_001_missing_file_gives_defaults_and_patches_persist() {
        let path = temp_path("settings.v1.json");
        let store = AppSettingsStore::load_from(path.clone());
        assert_eq!(*store.current(), Settings::default());
        assert!(store.load_error().is_none());
        let updated = store
            .patch(&json!({"gate": {"min_confidence": 0.7}, "d1": {"threshold_mode": "fixed"}}))
            .unwrap();
        assert_eq!(updated.gate.min_confidence, 0.7);
        let reopened = AppSettingsStore::load_from(path.clone());
        assert_eq!(*reopened.current(), *updated);
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["schema"], FILE_SCHEMA);
    }

    /// A3: the file has only the changed values, so a new default of a
    /// later version applies to the other settings.
    #[test]
    fn fr_set_001_the_file_has_only_the_changed_values() {
        let path = temp_path("settings.v2.json");
        let store = AppSettingsStore::load_from(path.clone());
        let saved = |path: &Path| -> Value {
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
        };
        store
            .patch(&json!({"d1": {"r_max_pct": 25.0}, "gate": {"min_confidence": 0.7}}))
            .unwrap();
        assert_eq!(
            saved(&path),
            json!({"schema": FILE_SCHEMA, "changes_only": true, "settings":
                {"d1": {"r_max_pct": 25.0}, "gate": {"min_confidence": 0.7}}})
        );
        // The user selected a value that was the default before: it stays.
        let reopened = AppSettingsStore::load_from(path.clone());
        assert_eq!(reopened.current().d1.r_max_pct, 25.0);
        // A reset to the default removes the value from the file.
        reopened
            .patch(&json!({"d1": {"r_max_pct": null}, "gate": {"min_confidence": null}}))
            .unwrap();
        assert_eq!(*reopened.current(), Settings::default());
        assert_eq!(saved(&path)["settings"], json!({}));
    }

    /// A file of 0.8.6 has each value. Its former detection defaults go,
    /// and a value that the user selected stays.
    #[test]
    fn fr_set_001_a_file_of_an_older_version_gets_the_new_defaults() {
        let path = temp_path("settings.v2.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut old = serde_json::to_value(Settings::default()).unwrap();
        old["d1"]["r_max_pct"] = json!(25.0);
        old["d2"]["min_gradient"] = json!(8.0);
        old["gate"]["jump_pct"] = json!(0.9);
        old["gate"]["radius_pct"] = json!(8.0);
        old["station"]["lane_number"] = json!(3);
        let text = json!({"schema": FILE_SCHEMA, "settings": old}).to_string();
        std::fs::write(&path, text).unwrap();
        let store = AppSettingsStore::load_from(path.clone());
        assert!(store.load_error().is_none(), "{:?}", store.load_error());
        let defaults = Settings::default();
        let current = store.current();
        assert_eq!(current.d1.r_max_pct, defaults.d1.r_max_pct);
        assert_eq!(current.d2.min_gradient, defaults.d2.min_gradient);
        assert_eq!(current.gate.radius_pct, defaults.gate.radius_pct);
        assert_eq!(current.gate.jump_pct, 0.9);
        assert_eq!(current.station.lane_number, 3);
        store
            .patch(&json!({"station": {"lane_number": 4}}))
            .unwrap();
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(
            saved["settings"],
            json!({"gate": {"jump_pct": 0.9}, "station": {"lane_number": 4}})
        );
    }

    /// Q-PAR-1: a stored file and an equipment layer with the retired
    /// `shot.velocity_lead_ms` load with their other values (A12), and the
    /// next save writes the file without the key.
    #[test]
    fn fr_set_001_retired_key_loads_and_is_removed_on_save() {
        let path = temp_path("settings.v1.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            json!({"schema": FILE_SCHEMA, "settings": {
                "shot": {"velocity_lead_ms": 12.0, "confirm_window_ms": 80}
            }})
            .to_string(),
        )
        .unwrap();
        let store = AppSettingsStore::load_from(path.clone());
        assert!(store.load_error().is_none(), "{:?}", store.load_error());
        assert_eq!(store.current().shot.confirm_window_ms, 80);
        let effective = store
            .set_equipment_layer(
                json!({"shot": {"velocity_lead_ms": 5.0}, "d1": {"threshold": 70}}),
                PROVISIONAL,
                None,
            )
            .unwrap();
        assert_eq!(effective.d1.threshold, 70);
        assert!(!store
            .equipment_layer()
            .to_string()
            .contains("velocity_lead_ms"));
        store.patch(&json!({"kf": {"q": 40.0}})).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(!saved.contains("velocity_lead_ms"), "{saved}");
        assert!(saved.contains("\"confirm_window_ms\": 80"), "{saved}");
    }

    /// A writer that keeps the log output of one test (A10 checks).
    #[derive(Clone, Default)]
    struct LogCapture(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for LogCapture {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// Makes the log checks independent of the other test threads.
    ///
    /// With one registered subscriber, `tracing` asks only the subscriber of
    /// the thread that uses a callsite first. A test thread without a
    /// subscriber then marks the callsite as "never used" for all threads.
    /// With two registered subscribers, `tracing` asks both. The second one
    /// lives until the end of the process.
    fn keep_callsites_active() {
        static SECOND: std::sync::OnceLock<tracing::Dispatch> = std::sync::OnceLock::new();
        SECOND.get_or_init(|| tracing::Dispatch::new(tracing_subscriber::registry()));
        tracing::callsite::rebuild_interest_cache();
    }

    /// Q-UX-2 (FR-PAR-002, A10): a stored `classic` trace colour preset
    /// loads as `oosst_default`, the station logs the migration once, and
    /// the next save writes the file without `classic`: `oosst_default` is
    /// the default, and the file has only the changed values.
    #[test]
    fn fr_par_002_classic_preset_loads_as_default_and_logs_the_migration() {
        let path = temp_path("settings.v1.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            json!({"schema": FILE_SCHEMA, "settings": {
                "display": {"trace_color_preset": "classic"}
            }})
            .to_string(),
        )
        .unwrap();
        let capture = LogCapture::default();
        let writer = capture.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        let store = tracing::subscriber::with_default(subscriber, || {
            keep_callsites_active();
            AppSettingsStore::load_from(path.clone())
        });
        assert!(store.load_error().is_none(), "{:?}", store.load_error());
        assert_eq!(
            store.current().display.trace_color_preset,
            oosst_core::settings::TraceColorPreset::OosstDefault
        );
        let log = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
        let entries: Vec<&str> = log
            .lines()
            .filter(|line| line.contains("migrated a removed setting value"))
            .collect();
        assert_eq!(entries.len(), 1, "{log}");
        assert!(entries[0].contains("display.trace_color_preset"), "{log}");
        assert!(entries[0].contains("classic"), "{log}");
        assert!(entries[0].contains("oosst_default"), "{log}");
        store.patch(&json!({"kf": {"q": 40.0}})).unwrap();
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["settings"], json!({"kf": {"q": 40.0}}));
        assert_eq!(
            AppSettingsStore::load_from(path)
                .current()
                .display
                .trace_color_preset,
            oosst_core::settings::TraceColorPreset::OosstDefault
        );
    }

    /// `remove-could-requirements` (docs/21 §12; FR-CAL-008, FR-DET-004,
    /// FR-NET-007; A10, A12): a stored file with the removed keys and the
    /// removed `D4` detector value loads with its other values. The station
    /// logs each removed key and each changed value once. `D4` becomes the
    /// schema default of `detector.primary`. The next save writes neither.
    #[test]
    fn fr_set_001_removed_could_keys_load_and_each_one_is_logged() {
        let path = temp_path("settings.v1.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            json!({"schema": FILE_SCHEMA, "settings": {
                "lens": {"focal_mm": 8.0, "k1": -0.02, "focal_px": 800.0},
                "d4": {"enabled": true},
                "network": {"https": true, "mdns": false},
                "detector": {"fusion": "single", "primary": "D4"}
            }})
            .to_string(),
        )
        .unwrap();
        let capture = LogCapture::default();
        let writer = capture.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        let store = tracing::subscriber::with_default(subscriber, || {
            keep_callsites_active();
            AppSettingsStore::load_from(path.clone())
        });
        assert!(store.load_error().is_none(), "{:?}", store.load_error());
        let current = store.current();
        assert_eq!(current.lens.focal_mm, Some(8.0));
        assert!(!current.network.mdns);
        assert_eq!(
            current.detector.fusion,
            oosst_core::settings::Fusion::Single
        );
        assert_eq!(
            current.detector.primary,
            oosst_core::settings::DetectorSettings::default().primary
        );
        let log = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
        let removed: Vec<&str> = log
            .lines()
            .filter(|line| line.contains("removed a retired setting"))
            .collect();
        assert_eq!(removed.len(), 4, "{log}");
        for key in ["lens.k1", "lens.focal_px", "d4.enabled", "network.https"] {
            assert_eq!(
                removed.iter().filter(|line| line.contains(key)).count(),
                1,
                "{key}: {log}"
            );
        }
        let migrated: Vec<&str> = log
            .lines()
            .filter(|line| line.contains("migrated a removed setting value"))
            .collect();
        assert_eq!(migrated.len(), 1, "{log}");
        assert!(migrated[0].contains("detector.primary"), "{log}");
        assert!(
            migrated[0].contains("D4") && migrated[0].contains("D1"),
            "{log}"
        );
        // The equipment layer migrates the same way.
        let effective = store
            .set_equipment_layer(
                json!({
                "d4": {"enabled": false},
                "detector": {"primary": "D4", "consensus_set": ["D3", "D4"]}
                }),
                PROVISIONAL,
                None,
            )
            .unwrap();
        assert_eq!(effective.detector.primary, current.detector.primary);
        assert_eq!(
            effective.detector.consensus_set,
            [oosst_core::settings::DetectorId::D3].into()
        );
        assert!(!store.equipment_layer().to_string().contains("D4"));
        store.patch(&json!({"kf": {"q": 40.0}})).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        for removed in ["\"k1\"", "focal_px", "\"d4\"", "https", "D4"] {
            assert!(!saved.contains(removed), "{removed}: {saved}");
        }
        assert!(saved.contains("\"focal_mm\": 8.0"), "{saved}");
    }

    /// A stored session snapshot (`session.settings_json`) with the removed
    /// keys parses after the same migration (A12), so the delay and the
    /// trace settings of an old session stay available.
    #[test]
    fn fr_set_001_stored_session_settings_with_removed_keys_parse() {
        let mut stored = serde_json::to_value(Settings::default()).unwrap();
        stored["lens"]["k1"] = json!(0.0);
        stored["lens"]["focal_px"] = Value::Null;
        stored["d4"] = json!({"enabled": false});
        stored["network"]["https"] = json!(false);
        stored["detector"]["primary"] = json!("D4");
        stored["trace"]["gap_break_ms"] = json!(80);
        let text = stored.to_string();
        assert!(serde_json::from_str::<Settings>(&text).is_err());
        let settings = stored_settings("test", &text, PROVISIONAL, None).expect("parses");
        assert_eq!(
            settings.trace.gap_break_ms,
            oosst_core::settings::AutoOr::Value(80)
        );
        assert_eq!(
            settings.detector.primary,
            oosst_core::settings::DetectorSettings::default().primary
        );
        assert!(stored_settings("test", "{not json", PROVISIONAL, None).is_none());
    }

    /// The equipment layer overrides the app layer, and the file keeps
    /// only the app layer (docs/14 §6, FR-PRO-002).
    #[test]
    fn fr_pro_002_equipment_layer_overrides_the_app_layer() {
        let path = temp_path("settings.v1.json");
        let store = AppSettingsStore::load_from(path.clone());
        store.patch(&json!({"d1": {"threshold": 90}})).unwrap();
        let effective = store
            .set_equipment_layer(json!({"d1": {"threshold": 70}}), PROVISIONAL, None)
            .unwrap();
        assert_eq!(effective.d1.threshold, 70);
        let effective = store
            .patch(&json!({"gate": {"min_confidence": 0.7}}))
            .unwrap();
        assert_eq!(
            (effective.d1.threshold, effective.gate.min_confidence),
            (70, 0.7)
        );
        assert!(store
            .set_equipment_layer(json!({"d1": {"threshold": 999}}), PROVISIONAL, None)
            .is_err());
        assert_eq!(store.current().d1.threshold, 70);
        assert_eq!(AppSettingsStore::load_from(path).current().d1.threshold, 90);
        store
            .set_equipment_layer(json!({}), PROVISIONAL, None)
            .unwrap();
        assert_eq!(store.current().d1.threshold, 90);
    }

    #[test]
    fn nfr_rel_022_a_stored_layer_keeps_its_good_values() {
        let store = AppSettingsStore::load_from(temp_path("settings.v2.json"));
        let layer = json!({"d1": {"threshold": 70, "future": 1}});
        store.use_stored_layer(layer, PROVISIONAL, None);
        let good = json!({"d1": {"threshold": 70}});
        assert_eq!(*store.equipment_layer(), good);
        assert_eq!(store.current().d1.threshold, 70);
        let error = store.load_error().expect("a reason");
        assert!(error.contains("future"), "{error}");
        // A change that does not store the profile keeps the message.
        store.apply(&json!({}), None).unwrap();
        assert!(store.load_error().is_some());
        // Another profile without a bad value removes it.
        store.use_stored_layer(good, PROVISIONAL, None);
        assert_eq!(store.load_error(), None);
    }

    #[test]
    fn fr_set_001_invalid_patch_changes_nothing() {
        let path = temp_path("settings.v1.json");
        let store = AppSettingsStore::load_from(path.clone());
        store.patch(&json!({"kf": {"q": 10.0}})).unwrap();
        let before = std::fs::read_to_string(&path).unwrap();
        let error = store.patch(&json!({"kf": {"q": 0.0}})).unwrap_err();
        assert!(error.to_string().contains("minimum"), "{error}");
        assert_eq!(store.current().kf.q, 10.0);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    }

    #[test]
    fn fr_set_001_corrupt_or_foreign_file_is_reported_not_overwritten() {
        for text in ["{not json", r#"{"schema":"other.v9","settings":{}}"#] {
            let path = temp_path("settings.v1.json");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            let store = AppSettingsStore::load_from(path.clone());
            assert_eq!(*store.current(), Settings::default());
            assert!(store.load_error().is_some());
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        }
    }

    #[test]
    fn nfr_rel_009_a_save_keeps_the_damaged_settings_file() {
        let path = temp_path("settings.v2.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{not json").unwrap();
        let store = AppSettingsStore::load_from(path.clone());
        store.patch(&json!({"kf": {"q": 10.0}})).unwrap();
        store.patch(&json!({"kf": {"q": 11.0}})).unwrap();
        let restored = AppSettingsStore::load_from(path.clone());
        assert_eq!(restored.load_error(), None);
        assert_eq!(restored.current().kf.q, 11.0);
        let copy = path.with_file_name("settings.v2.damaged.json");
        assert_eq!(std::fs::read_to_string(copy).unwrap(), "{not json");
    }

    /// A value of a different version must not reset the lane number.
    #[test]
    fn nfr_rel_022_a_refused_value_keeps_the_other_values_of_the_file() {
        for (schema, name) in [
            (FILE_SCHEMA, "settings.v2.json"),
            (FILE_SCHEMA_V1, "settings.v1.json"),
        ] {
            let path = temp_path(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let text = json!({"schema": schema, "changes_only": true, "settings":
                {"station": {"lane_number": 3}, "d1": {"future": 1}, "kf": {"q": 0.0}}})
            .to_string();
            std::fs::write(&path, &text).unwrap();
            let (store, capture) = with_log(|| AppSettingsStore::load_from(path.clone()));
            let log = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
            store.convert_v1(PROVISIONAL);
            assert_eq!(store.current().station.lane_number, 3, "{schema}");
            assert_eq!(store.current().kf.q, Settings::default().kf.q);
            let error = store.load_error().expect("a reason");
            for key in ["future", "kf.q"] {
                assert!(error.contains(key), "{error}");
                assert!(log.contains(key), "{log}");
            }
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
            store.patch(&json!({"d1": {"threshold": 70}})).unwrap();
            let reopened = AppSettingsStore::load_from(path.clone());
            assert_eq!(reopened.load_error(), None);
            assert_eq!(reopened.current().station.lane_number, 3);
            let copy = path.with_extension("damaged.json");
            assert_eq!(std::fs::read_to_string(copy).unwrap(), text);
        }
    }

    /// The settings file of each release has the name that the station looks
    /// for, and each value is usable. `tests/release_upgrade.rs` compares
    /// the values.
    #[test]
    fn nfr_data_002_settings_file_of_each_release_loads_by_its_name() {
        let releases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/releases");
        let mut count = 0;
        for entry in std::fs::read_dir(releases).unwrap() {
            let folder = entry.unwrap().path();
            let store = AppSettingsStore::load_with_fallback(
                folder.join(FILE_NAME),
                Some(folder.join(FILE_NAME_V1)),
                None,
            );
            assert_eq!(store.load_error(), None, "{}", folder.display());
            assert!(!store.first_start(), "{}", folder.display());
            assert_eq!(store.current().station.lane_number, 7);
            count += 1;
        }
        assert!(count >= 5, "{count} releases");
    }

    #[test]
    fn fr_set_001_partial_file_is_completed_with_defaults() {
        let path = temp_path("settings.v1.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{"schema":"oosst.settings.v1","settings":{"d1":{"threshold":90}}}"#,
        )
        .unwrap();
        let store = AppSettingsStore::load_from(path);
        assert_eq!(store.current().d1.threshold, 90);
        assert_eq!(store.current().d2, Settings::default().d2);
    }

    /// The lines of `capture` that contain `text`.
    fn logged(capture: &LogCapture, text: &str) -> Vec<String> {
        String::from_utf8(capture.0.lock().unwrap().clone())
            .unwrap()
            .lines()
            .filter(|line| line.contains(text))
            .map(str::to_owned)
            .collect()
    }

    /// A version 1 file of the 0.8.5 release with the former shot keys.
    fn v1_file() -> String {
        let set = |g5: bool, g7: bool| json!({"G1": true, "G2": true, "G3": true, "G4": true, "G5": g5, "G6": true, "G7": g7});
        json!({"schema": FILE_SCHEMA_V1, "settings": {
            "kf": {"q": 30.0},
            "shot": {
                "gates": {"dry": set(true, false), "air": set(false, false),
                    "cartridge": set(true, false)},
                "delay_us": {"dry": 1000, "air": 2000, "cartridge": 5000}
            }
        }})
        .to_string()
    }

    /// FR-SHOT-004 "Stored gate settings are converted" and FR-SHOT-007
    /// "Stored delays are converted" (design decision 6, A10, A12): a
    /// version 1 file loads, the conversion takes the context of the
    /// library, the station logs each converted key, and the next save
    /// writes version 2 after it keeps a copy of the version 1 file.
    #[test]
    fn fr_shot_004_fr_shot_007_version_1_file_is_converted() {
        let path = temp_path("app.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, v1_file()).unwrap();
        let capture = LogCapture::default();
        let writer = capture.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        let store = tracing::subscriber::with_default(subscriber, || {
            keep_callsites_active();
            let store = AppSettingsStore::load_from(path.clone());
            // The newest session is `air`; the profile is a `pistol_22`.
            store.convert_v1(MigrateContext {
                source_fire_mode: FireMode::Air,
                live_fire_mode: FireMode::Cartridge,
                keep_defaults: false,
            });
            store
        });
        assert!(store.load_error().is_none(), "{:?}", store.load_error());
        let shot = serde_json::to_value(&store.current().shot).unwrap();
        assert_eq!(shot["gates"]["aiming"], true);
        assert_eq!(shot["gates"]["relative_level"], false, "kept");
        assert_eq!(shot["gates"]["fingerprint"], false, "new default");
        assert_eq!(shot["gates"]["recoil"], false, "from the cartridge set");
        assert_eq!(shot["delay_us"], json!({"dry": 1000, "live": 5000}));
        assert_eq!(store.current().kf.q, 30.0);
        let lines = logged(&capture, "converted a shot setting");
        // 21 gates and the delays `air` and `cartridge`: `dry` keeps its key.
        assert_eq!(lines.len(), 23, "{lines:#?}");
        let g5 = lines
            .iter()
            .find(|line| line.contains("shot.gates.air.G5"))
            .expect("G5 logged");
        assert!(
            g5.contains("shot.gates.relative_level") && g5.contains("false"),
            "{g5}"
        );
        // The file does not change until the next save.
        assert_eq!(std::fs::read_to_string(&path).unwrap(), v1_file());
        store.patch(&json!({"kf": {"q": 40.0}})).unwrap();
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["schema"], "oosst.settings.v2");
        assert_eq!(saved["settings"]["shot"]["gates"]["relative_level"], false);
        assert!(saved["settings"]["shot"]["gates"].get("air").is_none());
        let copy = path.with_extension("v1.json");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), v1_file());
        // A second save keeps the copy as it is.
        store.patch(&json!({"kf": {"q": 41.0}})).unwrap();
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), v1_file());
        // The station reads the version 2 file again.
        let again = AppSettingsStore::load_from(path.clone());
        assert_eq!(again.current().kf.q, 41.0);
    }

    /// In the settings folder the station reads `settings.v1.json` when
    /// `settings.v2.json` does not exist, and writes `settings.v2.json`.
    /// The version 1 file stays for a rollback (A12).
    #[test]
    fn fr_shot_004_settings_folder_keeps_the_version_1_file() {
        let folder = temp_path("folder");
        std::fs::create_dir_all(&folder).unwrap();
        let v1 = folder.join(FILE_NAME_V1);
        std::fs::write(&v1, v1_file()).unwrap();
        let store =
            AppSettingsStore::load_with_fallback(folder.join(FILE_NAME), Some(v1.clone()), None);
        store.convert_v1(PROVISIONAL);
        assert_eq!(store.current().kf.q, 30.0);
        let shot = serde_json::to_value(&store.current().shot).unwrap();
        assert_eq!(shot["gates"]["relative_level"], true, "the dry set");
        assert_eq!(shot["delay_us"], json!({"dry": 1000, "live": 2000}));
        store.patch(&json!({"kf": {"q": 40.0}})).unwrap();
        let saved: Value =
            serde_json::from_str(&std::fs::read_to_string(folder.join(FILE_NAME)).unwrap())
                .unwrap();
        assert_eq!(saved["schema"], "oosst.settings.v2");
        assert_eq!(std::fs::read_to_string(&v1).unwrap(), v1_file());
        assert!(!folder.join("settings.v2.v1.json").exists());
        // An older station refuses version 2.
        let text = std::fs::read_to_string(folder.join(FILE_NAME)).unwrap();
        let unknown = text.replace("oosst.settings.v2", "oosst.settings.v3");
        assert!(parse(&unknown, None)
            .err()
            .is_some_and(|error| error.contains("unsupported settings schema")));
    }

    /// FR-SHOT-004 (design decision 6): an equipment layer with the former
    /// keys takes the gate set of the newest session with the profile.
    #[test]
    fn fr_shot_004_equipment_layer_is_converted() {
        let store = AppSettingsStore::load_from(temp_path("layer.json"));
        let layer = json!({"shot": {"gates": {"air": {"G5": false}, "dry": {"G4": false}}}});
        let current = store
            .set_equipment_layer(
                layer,
                MigrateContext {
                    source_fire_mode: FireMode::Air,
                    live_fire_mode: FireMode::Air,
                    keep_defaults: false,
                },
                None,
            )
            .expect("layer");
        assert!(!current.shot.gates.relative_level);
        assert!(current.shot.gates.aiming);
        assert_eq!(
            *store.equipment_layer(),
            json!({"shot": {"gates": {"relative_level": false}}})
        );
    }

    /// Runs `f` with a log capture (A10 checks).
    fn with_log<T>(f: impl FnOnce() -> T) -> (T, LogCapture) {
        let capture = LogCapture::default();
        let writer = capture.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        let result = tracing::subscriber::with_default(subscriber, || {
            keep_callsites_active();
            f()
        });
        (result, capture)
    }

    /// A10 checks: a log line of this test stays visible when a thread
    /// without a subscriber uses the callsite first.
    #[test]
    fn a10_a_callsite_used_first_by_another_thread_is_still_logged() {
        fn line() {
            tracing::warn!("a callsite of two threads");
        }
        let ((), capture) = with_log(|| {
            std::thread::scope(|scope| {
                scope.spawn(line);
            });
            line();
        });
        assert_eq!(logged(&capture, "a callsite of two threads").len(), 1);
    }

    const UNITS_LOG: &str = "converted a detection setting";

    /// FR-DET-008 "Stored pixel values are converted", app settings file
    /// (A10, A12): the former default is dropped, another value converts
    /// with the width of the saved camera mode, else with 1280 px. The
    /// station logs each converted key once, and the next save writes only
    /// the new keys.
    #[test]
    fn fr_det_008_stored_px_values_convert() {
        let folder = temp_path("units");
        std::fs::create_dir_all(&folder).unwrap();
        let former = json!({"schema": FILE_SCHEMA, "settings": {
            "gate": {"jump_px": 12, "min_confidence": 0.7},
            "d1": {"r_min_px": 10, "r_max_px": 320},
            "d2": {"inlier_tol_px": 0.64}
        }})
        .to_string();
        std::fs::write(folder.join(FILE_NAME), &former).unwrap();
        // The saved mode of the selected camera is 640 px wide.
        std::fs::write(
            folder.join("station-settings.v1.json"),
            json!({"selected_device_id": "cam", "modes": {"cam": {"fourcc": "GREY",
                "width": 640, "height": 480, "interval_numerator": 1,
                "interval_denominator": 60}}})
            .to_string(),
        )
        .unwrap();
        let (store, capture) = with_log(|| AppSettingsStore::load_in(&folder));
        assert!(store.load_error().is_none(), "{:?}", store.load_error());
        let current = store.current();
        assert_eq!(current.gate.jump_pct, 1.875);
        assert_eq!(current.gate.min_confidence, 0.7);
        assert_eq!(current.d1.r_min_pct, 0.8, "the former default");
        assert_eq!(current.d1.r_max_pct, 50.0);
        assert_eq!(current.d2.inlier_tol_pct, 0.1);
        let lines = logged(&capture, UNITS_LOG);
        assert_eq!(lines.len(), 4, "{lines:#?}");
        for (key, old, new) in [
            ("gate.jump_px", "12", "1.875"),
            ("d1.r_min_px", "10", "0.8"),
            ("d1.r_max_px", "320", "50.0"),
            ("d2.inlier_tol_px", "0.64", "0.1"),
        ] {
            let line = lines.iter().find(|line| line.contains(key)).expect(key);
            assert!(line.contains(&format!("old={old}")), "{line}");
            assert!(line.contains(&format!("new={new}")), "{line}");
            assert!(line.contains("width_px=640"), "{line}");
        }
        store.patch(&json!({"kf": {"q": 40.0}})).unwrap();
        let saved = std::fs::read_to_string(folder.join(FILE_NAME)).unwrap();
        for removed in ["jump_px", "r_min_px", "r_max_px", "inlier_tol_px"] {
            assert!(!saved.contains(removed), "{removed}: {saved}");
        }
        assert!(saved.contains("\"jump_pct\": 1.875"), "{saved}");

        // No saved camera mode: 1280 px.
        let path = temp_path("units-no-mode.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &former).unwrap();
        let (store, capture) = with_log(|| AppSettingsStore::load_from(path));
        let current = store.current();
        assert_eq!(current.gate.jump_pct, 0.9375);
        assert_eq!(current.d1.r_min_pct, 0.8);
        assert_eq!(current.d1.r_max_pct, 25.0);
        assert_eq!(current.d2.inlier_tol_pct, 0.05);
        assert_eq!(logged(&capture, "width_px=1280").len(), 4);
    }

    /// FR-DET-008: an equipment layer converts with the width of the
    /// camera mode of the profile, else with 1280 px, and each converted
    /// key is logged once.
    #[test]
    fn fr_det_008_equipment_layer_px_values_convert() {
        let store = AppSettingsStore::load_from(temp_path("units-layer.json"));
        let layer = json!({"gate": {"jump_px": 6.0}, "d1": {"r_max_px": 320}});
        let (current, capture) = with_log(|| {
            store
                .set_equipment_layer(layer.clone(), PROVISIONAL, Some(640))
                .expect("layer")
        });
        assert_eq!(current.gate.jump_pct, 3.0, "the new default");
        assert_eq!(current.d1.r_max_pct, 50.0);
        assert_eq!(
            *store.equipment_layer(),
            json!({"gate": {}, "d1": {"r_max_pct": 50.0}})
        );
        assert_eq!(logged(&capture, UNITS_LOG).len(), 2);
        let current = store
            .set_equipment_layer(layer, PROVISIONAL, None)
            .expect("layer");
        assert_eq!(current.d1.r_max_pct, 25.0);
    }

    /// FR-DET-008 (A9): the stored settings of a session keep the former
    /// default and convert with the image width of the session
    /// calibration, so the px values stay the same.
    #[test]
    fn fr_det_008_stored_session_settings_keep_their_px_values() {
        let mut stored = serde_json::to_value(Settings::default()).unwrap();
        for (group, old, new, value) in [
            ("gate", "jump_px", "jump_pct", json!(12.0)),
            ("d1", "r_min_px", "r_min_pct", json!(10)),
            ("d1", "r_max_px", "r_max_pct", json!(300)),
            ("d2", "inlier_tol_px", "inlier_tol_pct", json!(1.0)),
        ] {
            let fields = stored[group].as_object_mut().unwrap();
            fields.remove(new);
            fields.insert(old.to_owned(), value);
        }
        let text = stored.to_string();
        let context = MigrateContext {
            keep_defaults: true,
            ..PROVISIONAL
        };
        for width in [640, 1280] {
            let image_width = (width != 1280).then_some(width);
            let (settings, capture) =
                with_log(|| stored_settings("session settings", &text, context, image_width));
            let settings = settings.expect("parses");
            assert_eq!(settings.gate.jump_px(width), 12.0);
            assert_eq!(settings.d1.r_min_px(width), 10.0);
            assert_eq!(settings.d1.r_max_px(width), 300.0);
            assert!((settings.d2.inlier_tol_px(width) - 1.0).abs() < 1e-12);
            assert_eq!(logged(&capture, UNITS_LOG).len(), 4);
        }
    }
}
