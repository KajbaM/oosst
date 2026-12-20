//! The `--headless` start of a station without a screen, for example a
//! Raspberry Pi (NFR-INST-010, FR-NET-003, Q-PI-4, docs/17 §2).
//!
//! - On the first start (no stored settings file), the station stores
//!   `network.lan_enabled` and `network.mdns` as true. These are normal
//!   stored settings: a later start does not change them, so the owner
//!   can turn LAN access off in the UI. The other settings keep the
//!   schema defaults (A3).
//! - The owner claim window opens for `network.owner_claim_minutes`
//!   (`Pairing::open_claim`).

use crate::app_settings::AppSettingsStore;
use serde_json::json;
use std::time::Duration;

/// Stores LAN access and mDNS on at the first start. Returns true when it
/// changed the settings. Each decision goes to the log (A10).
pub fn provision(settings: &AppSettingsStore) -> Result<bool, String> {
    if !settings.first_start() {
        tracing::info!("headless start: the stored settings apply");
        return Ok(false);
    }
    settings
        .patch(&json!({"network": {"lan_enabled": true, "mdns": true}}))
        .map_err(|error| format!("headless first start: settings not stored: {error}"))?;
    tracing::info!(
        "headless first start: stored network.lan_enabled = true and network.mdns = true"
    );
    Ok(true)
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
        assert_eq!(provision(&first), Ok(true));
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
        assert_eq!(provision(&second), Ok(false));
        assert!(!second.current().network.lan_enabled);
        let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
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
