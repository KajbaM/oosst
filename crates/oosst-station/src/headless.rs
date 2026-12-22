//! The `--headless` start of a station without a screen, for example a
//! Raspberry Pi (NFR-INST-010, FR-NET-003, Q-PI-4, docs/17 §2).
//!
//! - On the first start (no stored settings file), the station stores
//!   `network.lan_enabled` and `network.mdns` as true. These are normal
//!   stored settings: a later start does not change them, so the owner
//!   can turn LAN access off in the UI. The other settings keep the
//!   schema defaults (A3).
//! - The first start also reads the file of `--firstboot`, for example
//!   `oosst-firstboot.toml` on the boot partition of the Raspberry Pi
//!   image. It can set the lane number and the lane name. A file that is
//!   not valid changes nothing, and the station still starts with LAN
//!   access, so the user can set the lane in the UI. The diagnostics show
//!   the result in `station.first_boot` (A10).
//! - The owner claim window opens for `network.owner_claim_minutes`
//!   (`Pairing::open_claim`).

use crate::app_settings::AppSettingsStore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{io::ErrorKind, path::Path, time::Duration};

/// The largest first-start file that the station reads.
const FIRST_BOOT_MAX_BYTES: u64 = 64 * 1024;

/// The first-start file (NFR-INST-010). The Wi-Fi network and the host
/// name are settings of the operating system: Raspberry Pi Imager sets
/// them.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FirstBootFile {
    lane_number: Option<i64>,
    lane_name: Option<String>,
}

/// The result of the first-start file, as the diagnostics show it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum FirstBoot {
    /// The start command has no `--firstboot`.
    NoFile,
    /// The station has stored settings, so it does not read the file.
    NotFirstStart,
    /// The file does not exist.
    Missing,
    /// The station stored the values of the file.
    Applied,
    /// The file is not valid. The station stored no value of it.
    Refused { error: String },
}

/// Reads the settings patch of the first-start file. `None` when the file
/// does not exist.
fn read_first_boot(path: &Path) -> Result<Option<Value>, String> {
    let size = match std::fs::metadata(path) {
        Ok(metadata) => metadata.len(),
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    if size > FIRST_BOOT_MAX_BYTES {
        return Err(format!(
            "the file has {size} bytes, more than {FIRST_BOOT_MAX_BYTES}"
        ));
    }
    let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    // A Windows editor can write a byte order mark.
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let file: FirstBootFile = toml::from_str(text).map_err(|error| error.to_string())?;
    let mut station = serde_json::Map::new();
    if let Some(number) = file.lane_number {
        station.insert("lane_number".into(), json!(number));
    }
    if let Some(name) = file.lane_name.as_deref().map(str::trim) {
        // An empty name means the host name, as in the settings.
        let name = (!name.is_empty()).then_some(name);
        station.insert("lane_name".into(), json!(name));
    }
    Ok(Some(json!({ "station": station })))
}

/// Stores LAN access and mDNS on at the first start, with the values of
/// the first-start file `first_boot`. Each decision goes to the log (A10).
/// The error is a failed write of the settings.
pub fn provision(
    settings: &AppSettingsStore,
    first_boot: Option<&Path>,
) -> Result<FirstBoot, String> {
    if !settings.first_start() {
        tracing::info!("headless start: the stored settings apply");
        return Ok(first_boot.map_or(FirstBoot::NoFile, |_| FirstBoot::NotFirstStart));
    }
    let network = json!({"network": {"lan_enabled": true, "mdns": true}});
    let mut result = FirstBoot::NoFile;
    if let Some(path) = first_boot {
        let stored = read_first_boot(path).and_then(|patch| {
            let Some(mut patch) = patch else {
                return Ok(FirstBoot::Missing);
            };
            // One write: the file and LAN access are stored together, or
            // the settings do not change.
            patch["network"] = network["network"].clone();
            settings
                .patch(&patch)
                .map(|_| FirstBoot::Applied)
                .map_err(|error| error.to_string())
        });
        result = stored.unwrap_or_else(|error| FirstBoot::Refused { error });
        match &result {
            FirstBoot::Refused { error } => {
                tracing::error!(file = %path.display(), %error, "first-start file refused");
            }
            result => tracing::info!(file = %path.display(), ?result, "first-start file"),
        }
    }
    if result != FirstBoot::Applied {
        settings
            .patch(&network)
            .map_err(|error| format!("headless first start: settings not stored: {error}"))?;
    }
    tracing::info!(
        "headless first start: stored network.lan_enabled = true and network.mdns = true"
    );
    Ok(result)
}

/// The owner claim window of `network.owner_claim_minutes`.
pub fn claim_window(minutes: u32) -> Duration {
    Duration::from_secs(u64::from(minutes) * 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfr_inst_010_headless_provisioning_only_on_the_first_start() {
        let path = std::env::temp_dir()
            .join(format!("oosst-headless-{}", uuid::Uuid::now_v7()))
            .join("settings.v2.json");
        let first = AppSettingsStore::load_from(path.clone());
        assert!(first.first_start());
        assert!(!first.current().network.lan_enabled);
        assert_eq!(provision(&first, None), Ok(FirstBoot::NoFile));
        assert!(first.current().network.lan_enabled);
        assert!(first.current().network.mdns);
        // The other settings keep the schema defaults (A3).
        let mut expected = oosst_core::settings::Settings::default();
        expected.network.lan_enabled = true;
        assert_eq!(*first.current(), expected);

        // The owner turns LAN access off; the next start keeps it off.
        first
            .patch(&json!({"network": {"lan_enabled": false}}))
            .expect("patch");
        let second = AppSettingsStore::load_from(path.clone());
        assert!(!second.first_start());
        assert_eq!(provision(&second, None), Ok(FirstBoot::NoFile));
        assert!(!second.current().network.lan_enabled);
        let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
    }

    /// A first start with the first-start file `text`: the store, the
    /// result and the folder.
    fn first_boot(text: Option<&str>) -> (AppSettingsStore, FirstBoot, std::path::PathBuf) {
        let folder = std::env::temp_dir().join(format!("oosst-firstboot-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&folder).expect("folder");
        let file = folder.join("oosst-firstboot.toml");
        if let Some(text) = text {
            std::fs::write(&file, text).expect("file");
        }
        let store = AppSettingsStore::load_from(folder.join("settings.v2.json"));
        let result = provision(&store, Some(&file)).expect("settings stored");
        (store, result, folder)
    }

    #[test]
    fn nfr_inst_010_first_boot_file_sets_the_lane_once() {
        let (store, result, folder) = first_boot(Some("lane_number = 3\nlane_name = \"Lane 3\"\n"));
        assert_eq!(result, FirstBoot::Applied);
        let settings = store.current();
        assert_eq!(settings.station.lane_number, 3);
        assert_eq!(settings.station.lane_name.as_deref(), Some("Lane 3"));
        assert!(settings.network.lan_enabled && settings.network.mdns);

        // A later start does not read the file: the UI owns the values.
        store
            .patch(&json!({"station": {"lane_number": 5}}))
            .expect("patch");
        let second = AppSettingsStore::load_from(folder.join("settings.v2.json"));
        let result = provision(&second, Some(&folder.join("oosst-firstboot.toml")));
        assert_eq!(result, Ok(FirstBoot::NotFirstStart));
        assert_eq!(second.current().station.lane_number, 5);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn nfr_inst_010_first_boot_file_is_optional() {
        for (text, expected) in [
            (None, FirstBoot::Missing),
            // All lines of the template are comments.
            (Some("# lane_number = 3\r\n"), FirstBoot::Applied),
            (Some("\u{feff}lane_name = \" \"\n"), FirstBoot::Applied),
        ] {
            let (store, result, folder) = first_boot(text);
            assert_eq!(result, expected, "{text:?}");
            let mut settings = oosst_core::settings::Settings::default();
            settings.network.lan_enabled = true;
            assert_eq!(*store.current(), settings, "{text:?}");
            let _ = std::fs::remove_dir_all(folder);
        }
    }

    #[test]
    fn nfr_inst_010_a_refused_first_boot_file_keeps_lan_access() {
        for text in [
            "lane_number = 0",
            "lane_number = 1000",
            "lane_number = \"3\"",
            "lane_number = 3\nlane = 4",
            "lane_name = Lane 3",
        ] {
            let (store, result, folder) = first_boot(Some(text));
            let FirstBoot::Refused { error } = result else {
                panic!("{text}: {result:?}");
            };
            assert!(!error.is_empty(), "{text}");
            let settings = store.current();
            assert_eq!(settings.station.lane_number, 1, "{text}");
            assert_eq!(settings.station.lane_name, None, "{text}");
            assert!(settings.network.lan_enabled, "{text}");
            let _ = std::fs::remove_dir_all(folder);
        }
        let (_, result, folder) = first_boot(Some(&"#".repeat(70_000)));
        assert!(matches!(result, FirstBoot::Refused { .. }));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn fr_net_003_claim_window_is_the_setting_in_minutes() {
        assert_eq!(claim_window(30), Duration::from_secs(1800));
        assert_eq!(claim_window(0), Duration::ZERO);
        assert_eq!(
            oosst_core::settings::Settings::default()
                .network
                .owner_claim_minutes,
            30
        );
    }
}
