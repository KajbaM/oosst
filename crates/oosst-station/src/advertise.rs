//! The mDNS advertisement of a running station (FR-NET-004, ADR-013):
//! start, change of the lane, and stop. `mdns.rs` has the record.

use crate::{mdns, network, AppState};
use std::sync::Arc;

/// Starts the mDNS advertisement when LAN access and `network.mdns` were
/// on at start (FR-NET-004, ADR-013). A failure is logged and shown in
/// `GET /api/v1/network`; the station runs without it (A10).
pub(crate) async fn advertise(
    state: &AppState,
    settings: &oosst_core::settings::Settings,
    port: u16,
) -> Option<mdns::Advertisement> {
    // The hub does not advertise `_oosst._tcp` (FR-HUB-002, docs/17 §1).
    if !state.mode.advertises() {
        state.network.set_mdns(mdns::State::Off("hub_mode"));
        return None;
    }
    let (lan_enabled, mdns_on) = (settings.network.lan_enabled, settings.network.mdns);
    let id = state.network.station_id().map(str::to_owned);
    let lane_name = settings.station.lane_name.clone();
    let lane_number = settings.station.lane_number;
    let started = tokio::task::spawn_blocking(move || {
        let host_name = network::host_name();
        let record = || {
            let station = mdns::Station {
                id: id.as_deref(),
                lane_name: lane_name.as_deref(),
                lane_number,
                host_name: host_name.as_deref(),
            };
            mdns::service_record(&station, port)
        };
        mdns::start(lan_enabled, mdns_on, record, mdns::open_daemon)
    })
    .await;
    let advertisement = match started {
        Ok(advertisement) => advertisement,
        Err(error) => {
            tracing::warn!(%error, "mDNS advertisement not started");
            state
                .network
                .set_mdns(mdns::State::Failed(format!("start failed: {error}")));
            return None;
        }
    };
    match advertisement.state() {
        mdns::State::Advertising { instance, host } => {
            println!(
                "OOSST mDNS: {instance} on http://{}:{port}/",
                host.trim_end_matches('.')
            );
        }
        mdns::State::Failed(error) => {
            println!("OOSST mDNS advertisement failed: {error}. The IP addresses still work.");
        }
        mdns::State::Off(_) => {}
    }
    state.network.set_mdns(advertisement.state().clone());
    Some(advertisement)
}

/// The mDNS advertisement. The lane watch and the shutdown share it.
pub(crate) type SharedAdvertisement = Arc<std::sync::Mutex<Option<mdns::Advertisement>>>;

/// Updates the mDNS record when `station.lane_name` or
/// `station.lane_number` changes (FR-PAR-019). These settings apply
/// live. The settings publish step gives each change
/// (`NetworkState::set_lane`). The task runs only while the station
/// advertises.
pub(crate) fn watch_lane(state: &AppState, advertisement: SharedAdvertisement, port: u16) {
    let advertising = matches!(
        lock(&advertisement)
            .as_ref()
            .map(mdns::Advertisement::state),
        Some(mdns::State::Advertising { .. })
    );
    if !advertising {
        return;
    }
    let network = Arc::clone(&state.network);
    let mut changes = network.lane_changes();
    changes.mark_unchanged();
    tokio::spawn(async move {
        while changes.changed().await.is_ok() {
            let (lane_name, lane_number) = changes.borrow_and_update().clone();
            let (advertisement, network_state) = (Arc::clone(&advertisement), Arc::clone(&network));
            let updated = tokio::task::spawn_blocking(move || {
                let host_name = network::host_name();
                let station = mdns::Station {
                    id: network_state.station_id(),
                    lane_name: lane_name.as_deref(),
                    lane_number,
                    host_name: host_name.as_deref(),
                };
                let record = mdns::service_record(&station, port)?;
                let mut advertisement = lock(&advertisement);
                let Some(advertisement) = advertisement.as_mut() else {
                    return Ok(None);
                };
                advertisement.update(&record)?;
                Ok::<_, String>(Some(advertisement.state().clone()))
            })
            .await;
            match updated {
                Ok(Ok(Some(state))) => network.set_mdns(state),
                // The station stopped the advertisement.
                Ok(Ok(None)) => return,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "mDNS lane update failed; the old record stays")
                }
                Err(error) => tracing::warn!(%error, "mDNS lane update failed"),
            }
        }
    });
}

pub(crate) fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Withdraws the mDNS record (goodbye packets) and stops the responder.
pub(crate) async fn stop_advertisement(advertisement: &SharedAdvertisement) {
    let advertisement = lock(advertisement).take();
    if let Some(advertisement) = advertisement {
        if let Err(error) = tokio::task::spawn_blocking(move || advertisement.stop()).await {
            tracing::warn!(%error, "mDNS advertisement not stopped");
        }
    }
}
