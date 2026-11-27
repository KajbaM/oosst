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

use arc_swap::ArcSwap;
use oosst_core::settings::{Settings, SettingsError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// On-disk schema id (A12).
const FILE_SCHEMA: &str = "oosst.settings.v1";

#[derive(Serialize, Deserialize)]
struct SettingsFile {
    schema: String,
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
    /// Why the saved file could not be used, shown to the user (A10).
    load_error: Option<String>,
}

impl AppSettingsStore {
    /// Loads `settings.v1.json` of the settings folder `config_dir`, or the
    /// `OOSST_APP_SETTINGS_PATH` override.
    pub fn load_in(config_dir: &std::path::Path) -> Self {
        Self::load_from(default_path(config_dir))
    }

    /// Loads `path`. A missing file gives defaults; an unreadable or invalid
    /// file gives defaults plus a visible `load_error`, and the file is left
    /// untouched until the user saves a valid change.
    pub fn load_from(path: PathBuf) -> Self {
        let (settings, load_error) = match std::fs::read_to_string(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                (Settings::default(), None)
            }
            Err(error) => (
                Settings::default(),
                Some(format!("{}: {error}", path.display())),
            ),
            Ok(text) => match parse(&text) {
                Ok(settings) => (settings, None),
                Err(error) => {
                    tracing::warn!(path = %path.display(), %error, "ignoring invalid settings file");
                    (
                        Settings::default(),
                        Some(format!("{}: {error}", path.display())),
                    )
                }
            },
        };
        Self {
            path,
            base: ArcSwap::from_pointee(settings.clone()),
            equipment: ArcSwap::from_pointee(Value::Object(serde_json::Map::new())),
            current: ArcSwap::from_pointee(settings),
            write: Mutex::new(()),
            load_error,
        }
    }

    pub fn current(&self) -> Arc<Settings> {
        self.current.load_full()
    }

    /// The app layer without the equipment layer (FR-SET-011 export).
    pub fn base(&self) -> Arc<Settings> {
        self.base.load_full()
    }

    pub fn load_error(&self) -> Option<&str> {
        self.load_error.as_deref()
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
        write_atomically(&self.path, &base)
            .map_err(|error| SettingsError(vec![format!("saving settings: {error}")]))?;
        self.base.store(Arc::new(base));
        self.equipment.store(layer);
        self.current.store(Arc::clone(&next));
        Ok(next)
    }

    /// Replaces the equipment layer (FR-PRO-002). Returns the effective
    /// settings. Nothing changes when the layer is not valid.
    pub fn set_equipment_layer(&self, layer: Value) -> Result<Arc<Settings>, SettingsError> {
        let _guard = self
            .write
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut layer = layer;
        log_retired("equipment layer", &mut layer);
        let next = Arc::new(self.base.load().apply_patch(&layer)?);
        self.equipment.store(Arc::new(layer));
        self.current.store(Arc::clone(&next));
        Ok(next)
    }
}

/// Removes the retired keys of a settings document and logs each one with
/// its old value (A10, A12; `oosst_core::settings::RETIRED_KEYS`).
pub(crate) fn log_retired(source: &str, document: &mut Value) {
    for (key, value) in oosst_core::settings::strip_retired(document) {
        tracing::info!(source, key, %value, "removed a retired setting");
    }
}

fn parse(text: &str) -> Result<Settings, String> {
    let mut file: SettingsFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    log_retired("settings file", &mut file.settings);
    if file.schema != FILE_SCHEMA {
        return Err(format!(
            "unsupported settings schema `{}` (expected `{FILE_SCHEMA}`)",
            file.schema
        ));
    }
    // A stored document is a patch over the defaults, so keys added in a
    // newer schema version get their defaults (forward-compatible reads).
    Settings::default()
        .apply_patch(&file.settings)
        .map_err(|e| e.to_string())
}

fn write_atomically(path: &Path, settings: &Settings) -> Result<(), String> {
    let file = SettingsFile {
        schema: FILE_SCHEMA.to_owned(),
        settings: serde_json::to_value(settings).map_err(|e| e.to_string())?,
    };
    let text = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, text).map_err(|e| e.to_string())?;
    std::fs::rename(&temporary, path).map_err(|e| e.to_string())
}

fn default_path(config_dir: &std::path::Path) -> PathBuf {
    if let Some(path) = std::env::var_os("OOSST_APP_SETTINGS_PATH") {
        return PathBuf::from(path);
    }
    config_dir.join("settings.v1.json")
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

    /// The equipment layer overrides the app layer, and the file keeps
    /// only the app layer (docs/14 §6, FR-PRO-002).
    #[test]
    fn fr_pro_002_equipment_layer_overrides_the_app_layer() {
        let path = temp_path("settings.v1.json");
        let store = AppSettingsStore::load_from(path.clone());
        store.patch(&json!({"d1": {"threshold": 90}})).unwrap();
        let effective = store
            .set_equipment_layer(json!({"d1": {"threshold": 70}}))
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
            .set_equipment_layer(json!({"d1": {"threshold": 999}}))
            .is_err());
        assert_eq!(store.current().d1.threshold, 70);
        assert_eq!(AppSettingsStore::load_from(path).current().d1.threshold, 90);
        store.set_equipment_layer(json!({})).unwrap();
        assert_eq!(store.current().d1.threshold, 90);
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
}
