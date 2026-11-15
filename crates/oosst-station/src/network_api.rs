//! The network state of the running station and `GET /api/v1/network`
//! (FR-NET-004, FR-SET-008, docs/17 §4.8).
//!
//! `network.lan_enabled` and `network.mdns` apply at start. Thus the
//! station keeps the values of the start here. The answer shows them, and
//! `restart_required` is true when the stored settings differ.

use crate::{access::Role, mdns, security::Policy, shooters_api::ApiError, AppState};
use axum::{
    extract::State,
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde_json::json;
use std::{
    collections::BTreeSet,
    net::SocketAddrV4,
    sync::{Arc, Mutex, PoisonError},
};
use tokio::sync::watch;

/// The network values of the start of the station.
pub struct NetworkState {
    lan_enabled: bool,
    mdns: bool,
    station_id: Option<String>,
    advertisement: Mutex<mdns::State>,
    /// The last published `station.lane_name` and `station.lane_number`
    /// (FR-PAR-019). The mDNS lane watch receives each change.
    lane: watch::Sender<LaneSettings>,
}

/// `station.lane_name` and `station.lane_number`.
pub type LaneSettings = (Option<String>, u16);

impl NetworkState {
    /// `lan_enabled` and `mdns` are the settings at start.
    pub fn new(lan_enabled: bool, mdns: bool, station_id: Option<String>) -> Self {
        let reason = match (lan_enabled, mdns) {
            (false, _) => "lan_off",
            (true, false) => "mdns_off",
            (true, true) => "not_started",
        };
        Self {
            lan_enabled,
            mdns,
            station_id,
            advertisement: Mutex::new(mdns::State::Off(reason)),
            lane: watch::Sender::new(lane_settings(
                &oosst_core::settings::StationSettings::default(),
            )),
        }
    }

    /// A station with the default network settings and without a
    /// station id (tests).
    #[cfg(test)]
    pub fn local() -> Arc<Self> {
        let defaults = oosst_core::settings::NetworkSettings::default();
        Arc::new(Self::new(defaults.lan_enabled, defaults.mdns, None))
    }

    /// The persistent station id (docs/17 §3.2).
    pub fn station_id(&self) -> Option<&str> {
        self.station_id.as_deref()
    }

    /// Stores the lane settings of `station`. True when they changed.
    pub fn set_lane(&self, station: &oosst_core::settings::StationSettings) -> bool {
        let lane = lane_settings(station);
        self.lane.send_if_modified(|last| {
            let changed = *last != lane;
            *last = lane;
            changed
        })
    }

    /// The lane settings; `changed()` wakes after each change.
    pub fn lane_changes(&self) -> watch::Receiver<LaneSettings> {
        self.lane.subscribe()
    }

    /// Sets the state of the mDNS advertisement.
    pub fn set_mdns(&self, state: mdns::State) {
        *self
            .advertisement
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = state;
    }

    fn mdns(&self) -> mdns::State {
        self.advertisement
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

fn lane_settings(station: &oosst_core::settings::StationSettings) -> LaneSettings {
    (station.lane_name.clone(), station.lane_number)
}

/// The LAN URLs (docs/17 §4.8): `http://<address>:<port>/` for each
/// interface address, then the mDNS URL while the station advertises it.
/// The LAN host names of the policy have the bound port.
fn urls(lan_hosts: &BTreeSet<String>, mdns_host: Option<&str>) -> Vec<String> {
    let mut urls: Vec<String> = lan_hosts
        .iter()
        .filter(|host| host.parse::<SocketAddrV4>().is_ok())
        .map(|host| format!("http://{host}/"))
        .collect();
    if let Some(mdns_host) = mdns_host {
        let prefix = format!("{}:", mdns_host.trim_end_matches('.'));
        urls.extend(
            lan_hosts
                .iter()
                .filter(|host| host.starts_with(&prefix))
                .map(|host| format!("http://{host}/")),
        );
    }
    urls
}

/// `GET /api/v1/network` (owner only): the LAN state, the URLs, a QR code
/// of the first URL and the mDNS state.
pub async fn info(
    State(state): State<AppState>,
    role: Option<Extension<Role>>,
    policy: Option<Extension<Arc<Policy>>>,
) -> Result<Response, ApiError> {
    // The route layer already checked the role; check it again (fail closed).
    if role.map(|Extension(role)| role) != Some(Role::Owner) {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "not_allowed",
            "only the owner reads the network state",
        ));
    }
    let Some(Extension(policy)) = policy else {
        return Err(ApiError::internal("no Host policy"));
    };
    let network = &state.network;
    let advertisement = network.mdns();
    let mdns_host = match &advertisement {
        mdns::State::Advertising { host, .. } => Some(host.as_str()),
        _ => None,
    };
    let urls = if network.lan_enabled {
        urls(policy.lan_hosts(), mdns_host)
    } else {
        Vec::new()
    };
    let qr_svg = urls
        .first()
        .map(|url| crate::pairing_api::qr_svg(url))
        .transpose()?;
    let stored = state.app_settings.current();
    let restart_required =
        stored.network.lan_enabled != network.lan_enabled || stored.network.mdns != network.mdns;
    let mut response = Json(json!({
        "lan_enabled": network.lan_enabled,
        "mdns": mdns_host.is_some(),
        "mdns_state": advertisement.to_json(),
        "port": policy.port(),
        "station_id": network.station_id,
        "urls": urls,
        "qr_svg": qr_svg,
        "restart_required": restart_required,
    }))
    .into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}
