//! Persisted station-wide settings document (docs/14 §6, appendix A).
//!
//! Holds one `oosst_core::settings::Settings` value, validated against the
//! core schema on every change and written atomically. Readers (for example
//! the vision worker) take a cheap snapshot per use; writers apply a
//! validated merge patch.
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
    current: ArcSwap<Settings>,
    /// Serialises writers; readers never take it.
    write: Mutex<()>,
    /// Why the saved file could not be used, shown to the user (A10).
    load_error: Option<String>,
}

impl AppSettingsStore {
    pub fn load() -> Self {
        Self::load_from(default_path())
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
            current: ArcSwap::from_pointee(settings),
            write: Mutex::new(()),
            load_error,
        }
    }

    pub fn current(&self) -> Arc<Settings> {
        self.current.load_full()
    }

    pub fn load_error(&self) -> Option<&str> {
        self.load_error.as_deref()
    }

    /// Applies a validated RFC 7386 merge patch and persists the result.
    /// Nothing changes (in memory or on disk) when validation or the write
    /// fails.
    pub fn patch(&self, patch: &Value) -> Result<Arc<Settings>, SettingsError> {
        let _guard = self
            .write
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let next = self.current.load().apply_patch(patch)?;
        write_atomically(&self.path, &next)
            .map_err(|error| SettingsError(vec![format!("saving settings: {error}")]))?;
        let next = Arc::new(next);
        self.current.store(Arc::clone(&next));
        Ok(next)
    }
}

fn parse(text: &str) -> Result<Settings, String> {
    let file: SettingsFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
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

fn default_path() -> PathBuf {
    if let Some(path) = std::env::var_os("OOSST_APP_SETTINGS_PATH") {
        return PathBuf::from(path);
    }
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(std::env::temp_dir)
        .join("oosst")
        .join("settings.v1.json")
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
