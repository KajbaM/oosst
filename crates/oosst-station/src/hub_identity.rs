//! The identity check of the hub (FR-HUB-002, FR-HUB-003, docs/17 §4.9).
//!
//! The hub knows a station by its station id, but it connects to an
//! address. After a restart of the router, the address of one lane can
//! belong to another lane. So the hub reads `GET /api/v1/info` first and
//! compares the station id. It sends a PIN, a token or a command only to
//! the station that it means. The check finds an address that moved. It is
//! not a proof against a device that copies a station id.

use crate::{
    hub_client::{self, Failure, StationInfo},
    hub_discovery::{self, Discovery, Event, Sighting},
    hub_stations_api::api_error,
    shooters_api::ApiError,
    task_guard::TaskGuard,
};
use axum::http::StatusCode;
use serde_json::json;
use std::{
    net::SocketAddr,
    sync::{atomic::Ordering, Arc},
    time::{Duration, Instant},
};

/// The time between two checks of the stations in [`watch`].
pub const CHECK_INTERVAL: Duration = Duration::from_secs(15);

/// The time that a correct check stays valid for a range command. It is
/// longer than one interval of [`watch`] with its time-outs.
const VALID: Duration = Duration::from_secs(45);

/// The address and the `Host` header of a listed station. An address
/// that is not local is refused and counted (ADR-023, A10).
fn listed(discovery: &Discovery, station_id: &str) -> Result<(SocketAddr, String), ApiError> {
    let entry = discovery.station(station_id).ok_or_else(|| {
        ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "the hub does not list this station",
        )
    })?;
    if !hub_discovery::is_local_address(entry.address) {
        discovery.refused(entry.address, "station");
        return Err(api_error(Failure::NotLocal(entry.address)));
    }
    let address = SocketAddr::new(entry.address, entry.port);
    Ok((address, address.to_string()))
}

/// The address and the `Host` header of the station `station_id`, after
/// `GET /api/v1/info` at that address gave this station id. The answer
/// also refreshes the name, the lane and the state of the list entry.
pub(crate) async fn address(
    discovery: &Discovery,
    station_id: &str,
) -> Result<(SocketAddr, String), ApiError> {
    let (address, authority) = listed(discovery, station_id)?;
    let sent_ms = hub_discovery::now_unix_ms();
    let info = hub_client::get_info(address, &authority, discovery.limits)
        .await
        .and_then(|info| hub_client::station_info(&info));
    let received_ms = hub_discovery::now_unix_ms();
    match info {
        Ok(info) if info.station_id == station_id => {
            if let Some(time_ms) = info.time_unix_ms {
                hub_discovery::lock(&discovery.clocks).insert(
                    station_id.to_owned(),
                    clock_difference(time_ms, sent_ms, received_ms),
                );
            }
            seen(discovery, info, address);
            Ok((address, authority))
        }
        Ok(info) => {
            other_station(discovery, station_id, &info.station_id, address);
            Err(ApiError::new(
                StatusCode::CONFLICT,
                "station_changed",
                "another station answers at the address of this station: add this station again with its new address",
            )
            .with_details(json!({"answered": info.station_id})))
        }
        Err(failure) => {
            tracing::debug!(%station_id, %address, ?failure, "no identity of the station");
            not_reached(discovery, station_id);
            Err(api_error(failure))
        }
    }
}

/// Station time minus hub time in ms. The station answered between
/// `sent_ms` and `received_ms`, so a time in this interval gives 0. The web
/// client does the same for its station (`stationClock.ts`).
fn clock_difference(station_ms: i64, sent_ms: i64, received_ms: i64) -> i64 {
    if station_ms < sent_ms {
        station_ms.saturating_sub(sent_ms)
    } else {
        station_ms.saturating_sub(received_ms).max(0)
    }
}

/// [`address`] without a request when a check of the last [`VALID`] time
/// was correct for the listed address. A start of all lanes then has no
/// extra wait (FR-HUB-005).
pub(crate) async fn recent_address(
    discovery: &Discovery,
    station_id: &str,
) -> Result<(SocketAddr, String), ApiError> {
    let (listed, authority) = listed(discovery, station_id)?;
    let known = hub_discovery::lock(&discovery.identified)
        .get(station_id)
        .is_some_and(|(address, at)| *address == listed && at.elapsed() < VALID);
    if known {
        return Ok((listed, authority));
    }
    address(discovery, station_id).await
}

/// Refreshes the list entry with the answer `info` of `address`.
fn seen(discovery: &Discovery, info: StationInfo, address: SocketAddr) {
    let Some(entry) = discovery.station(&info.station_id) else {
        return;
    };
    // mDNS can move the entry during the request. The newer address stays.
    if SocketAddr::new(entry.address, entry.port) != address {
        return;
    }
    hub_discovery::lock(&discovery.identified)
        .insert(info.station_id.clone(), (address, Instant::now()));
    discovery.apply(Event::Resolved(Sighting {
        station_id: info.station_id,
        name: info.name,
        lane: info.lane,
        addresses: vec![address.ip()],
        port: address.port(),
        instance: None,
        url: None,
        source: entry.source,
    }));
}

fn other_station(discovery: &Discovery, station_id: &str, answered: &str, address: SocketAddr) {
    discovery.mismatches.fetch_add(1, Ordering::Relaxed);
    tracing::warn!(%station_id, %answered, %address,
        "another station answers at the address of a hub station; the token stays");
    not_reached(discovery, station_id);
}

fn not_reached(discovery: &Discovery, station_id: &str) {
    hub_discovery::lock(&discovery.identified).remove(station_id);
    hub_discovery::lock(&discovery.clocks).remove(station_id);
    discovery.apply(Event::Unreachable {
        station_id: station_id.to_owned(),
    });
}

/// Finds the station `station_id` again at the URL that the user added.
/// The hub resolves a host name again, so a lane that starts after the hub
/// or that has a new address comes back (FR-HUB-002).
async fn resolve_again(discovery: &Discovery, station_id: &str, url: &str) {
    let found = async {
        let parsed = hub_client::parse_url(url)?;
        let addresses = hub_client::addresses(&parsed, hub_discovery::is_local_address).await?;
        for address in addresses {
            let info = hub_client::get_info(address, &parsed.authority(), discovery.limits).await;
            if let Ok(info) = info.and_then(|info| hub_client::station_info(&info)) {
                if info.station_id == station_id {
                    return Ok(Some((address, info)));
                }
            }
        }
        Ok::<_, Failure>(None)
    };
    if let Ok(Some((address, info))) = found.await {
        discovery.move_to(station_id, address.ip(), address.port());
        seen(discovery, info, address);
        tracing::info!(%station_id, %address, "hub found a station again");
    }
}

/// Checks the identity and the token of each station once.
pub async fn check_all(discovery: &Arc<Discovery>) {
    let mut checks = tokio::task::JoinSet::new();
    for entry in discovery.stations() {
        let discovery = Arc::clone(discovery);
        checks.spawn(async move {
            let id = entry.station_id;
            if discovery.tokens.is_paired(&id) {
                crate::hub_pairing::verify(&discovery, &id).await;
            } else {
                let _ = address(&discovery, &id).await;
            }
            let offline = discovery
                .station(&id)
                .is_some_and(|entry| entry.state == hub_discovery::Presence::Offline);
            if let (true, Some(url)) = (offline, entry.url) {
                resolve_again(&discovery, &id, &url).await;
            }
        });
    }
    while checks.join_next().await.is_some() {}
}

/// Checks the stations every [`CHECK_INTERVAL`] in a task (NFR-REL-021).
pub fn watch(guard: &TaskGuard, discovery: &Arc<Discovery>) {
    let discovery = Arc::clone(discovery);
    guard.run("check of the lanes", move || {
        let discovery = Arc::clone(&discovery);
        async move {
            let mut interval = tokio::time::interval(CHECK_INTERVAL);
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                interval.tick().await;
                check_all(&discovery).await;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::clock_difference;

    /// FR-HUB-004: a slow answer is no difference of the clocks.
    #[test]
    fn fr_hub_004_clock_difference_of_a_lane() {
        assert_eq!(clock_difference(1_500, 1_000, 6_000), 0);
        assert_eq!(clock_difference(400, 1_000, 6_000), -600);
        assert_eq!(clock_difference(7_000, 1_000, 6_000), 1_000);
        assert_eq!(clock_difference(i64::MIN, 1_000, 6_000), i64::MIN);
    }
}
