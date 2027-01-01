//! The station list routes of the hub (FR-HUB-002, docs/17 §4.9,
//! ADR-023).
//!
//! - `GET /api/v1/hub/stations` (`read`) gives the stations sorted by the
//!   lane number, with `paired` (FR-HUB-003), and the state of the mDNS
//!   browse.
//! - `POST /api/v1/hub/stations` (`owner`) with `{url}` adds a station by
//!   its address. The hub reads `GET /api/v1/info` of the station and
//!   stores the manual stations in [`FILE_NAME`] in its data folder.
//! - `DELETE /api/v1/hub/stations/{station_id}` (`owner`) removes a
//!   station and its token.
//! - `GET /api/v1/hub/stations/{station_id}/targets/{target_id}` (`read`)
//!   gives a target definition from the library of the lane (FR-HUB-004).
//! - `GET /api/v1/hub/stations/{station_id}/session` (`read`) gives the
//!   session of the lane with all its shots (FR-HUB-009).
//! - In station mode all routes give 409 `not_supported_in_station_mode`
//!   and open no connection (NFR-SEC-002).

use crate::{
    hub_client::{self, Call, Failure, StationInfo},
    hub_discovery::{self, Discovery, Entry, Event, Sighting, Source},
    shooters_api::ApiError,
    stored_file, AppState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    net::{IpAddr, SocketAddr},
    path::Path as FilePath,
    sync::Arc,
};

/// The file of the manual stations in the data folder of the hub.
pub const FILE_NAME: &str = "hub-stations.v1.json";
/// The `schema` of [`FILE_NAME`] (A12).
pub const FILE_SCHEMA: &str = "oosst.hub_stations.v1";
/// The rejection code of a hub route on a station.
pub const STATION_MODE_CODE: &str = "not_supported_in_station_mode";

/// The body of `POST /api/v1/hub/stations`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddStation {
    url: String,
}

/// One manual station of [`FILE_NAME`].
#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Stored {
    station_id: String,
    name: String,
    lane: u16,
    url: String,
    address: IpAddr,
    port: u16,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct StoredFile {
    schema: String,
    stations: Vec<Stored>,
}

/// The discovery of the hub, else 409 `not_supported_in_station_mode`.
pub(crate) fn discovery(state: &AppState) -> Result<&Arc<Discovery>, ApiError> {
    state.stations.as_ref().ok_or_else(|| {
        state.stats.hub_mode_refused();
        tracing::warn!("hub station route refused in station mode");
        ApiError::new(
            StatusCode::CONFLICT,
            STATION_MODE_CODE,
            "the station list is a hub route: start the station with --hub",
        )
    })
}

/// `GET /api/v1/hub/stations`.
pub async fn list(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let discovery = discovery(&state)?;
    let stations: Vec<Value> = discovery
        .stations()
        .iter()
        .map(|entry| entry_json(discovery, entry))
        .collect();
    Ok(Json(json!({
        "stations": stations,
        "discovery": discovery.state_json(),
        "relay": discovery.relay.json(),
        "range": discovery.range.json(),
        "collect": discovery.collect.json(),
        // The UI compares it with the clock of the browser (FR-HUB-004).
        "time_unix_ms": hub_discovery::now_unix_ms(),
        // A page that stays open during an update compares it with its own
        // version (FR-HUB-004).
        "core_version": oosst_core::VERSION,
    })))
}

/// One station of the list, with `paired` (FR-HUB-003) and `collect`
/// (FR-HUB-007).
fn entry_json(discovery: &Discovery, entry: &Entry) -> Value {
    let mut station = json!(entry);
    station["paired"] = json!(discovery.tokens.is_paired(&entry.station_id));
    station["collect"] = discovery.collect.lane_json(&entry.station_id);
    station["clock_difference_ms"] =
        json!(hub_discovery::lock(&discovery.clocks).get(&entry.station_id));
    station
}

/// The docs/17 §4.9 answer of a client failure.
pub(crate) fn api_error(failure: Failure) -> ApiError {
    match failure {
        Failure::Invalid(message) => {
            ApiError::new(StatusCode::BAD_REQUEST, "invalid_args", message)
        }
        Failure::NotLocal(address) => ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_args",
            format!(
                "the hub connects only to loopback, private and link-local addresses, not to {address}"
            ),
        )
        .with_details(json!({"field": "url", "address": address.to_string()})),
        Failure::Unreachable(message) => ApiError::new(
            StatusCode::BAD_GATEWAY,
            "station_unreachable",
            format!("the hub did not reach the station: {message}"),
        ),
        Failure::Timeout => ApiError::new(
            StatusCode::GATEWAY_TIMEOUT,
            "station_timeout",
            "the station did not answer in time",
        ),
        Failure::Answer(reason) => ApiError::new(
            StatusCode::BAD_GATEWAY,
            "station_invalid_answer",
            format!("the answer of GET /api/v1/info is not a station answer ({reason})"),
        )
        .with_details(json!({ "reason": reason })),
    }
}

/// Reads the station at `url` and applies the answer. A refused address
/// is counted and logged (A10).
async fn check(discovery: &Discovery, url: &str) -> Result<Entry, ApiError> {
    let (info, address, url) = read(discovery, url).await.map_err(api_error)?;
    if let Some(other) = copy_of(discovery, &info, address).await {
        tracing::warn!(station_id = %info.station_id, %address, %other,
            "two stations have the same station id");
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "duplicate_station_id",
            format!("the station at {other} has the same station id: one library is a copy of the other"),
        )
        .with_details(json!({"address": other.to_string()})));
    }
    let station_id = info.station_id.clone();
    discovery.apply(Event::Resolved(Sighting {
        station_id: info.station_id,
        name: info.name,
        lane: info.lane,
        addresses: vec![address.ip()],
        port: address.port(),
        instance: None,
        url: Some(url),
        source: Source::Manual,
    }));
    discovery
        .station(&station_id)
        .ok_or_else(|| api_error(Failure::Answer("no_station_id")))
}

/// The listed address of another running station with the station id of
/// `info`. A station that answers at two addresses has one epoch.
async fn copy_of(
    discovery: &Discovery,
    info: &StationInfo,
    address: SocketAddr,
) -> Option<SocketAddr> {
    let entry = discovery.station(&info.station_id)?;
    let listed = SocketAddr::new(entry.address, entry.port);
    if listed == address || !hub_discovery::is_local_address(entry.address) {
        return None;
    }
    let answer = hub_client::get_info(listed, &listed.to_string(), discovery.limits).await;
    let other = hub_client::station_info(&answer.ok()?).ok()?;
    let copy = other.station_id == info.station_id && other.epoch != info.epoch;
    copy.then_some(listed)
}

/// Reads the station at `url`: its values, its address and the URL text.
async fn read(
    discovery: &Discovery,
    url: &str,
) -> Result<(StationInfo, SocketAddr, String), Failure> {
    let parsed = hub_client::parse_url(url)?;
    let addresses = hub_client::addresses(&parsed, hub_discovery::is_local_address)
        .await
        .inspect_err(|failure| {
            if let Failure::NotLocal(address) = failure {
                discovery.refused(*address, "manual");
            }
        })?;
    let mut last = Failure::Unreachable("no address".to_owned());
    for address in addresses {
        match hub_client::get_info(address, &parsed.authority(), discovery.limits).await {
            Ok(info) => {
                let info = hub_client::station_info(&info)?;
                return Ok((info, address, parsed.text()));
            }
            Err(failure) => last = failure,
        }
    }
    Err(last)
}

/// `POST /api/v1/hub/stations` `{url}`.
pub async fn add(
    State(state): State<AppState>,
    Json(body): Json<AddStation>,
) -> Result<Json<Value>, ApiError> {
    let discovery = Arc::clone(discovery(&state)?);
    let entry = check(&discovery, &body.url).await?;
    tracing::info!(station_id = %entry.station_id, address = %entry.address, port = entry.port,
        "hub added a station by address");
    write_files(Arc::clone(&discovery), save).await?;
    Ok(Json(entry_json(&discovery, &entry)))
}

/// Runs `write` in the blocking pool.
async fn write_files(
    discovery: Arc<Discovery>,
    write: impl FnOnce(&Discovery) -> Result<(), String> + Send + 'static,
) -> Result<(), ApiError> {
    match tokio::task::spawn_blocking(move || write(&discovery)).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(error)) => Err(ApiError::internal(error)),
        Err(error) => Err(ApiError::internal(error.to_string())),
    }
}

/// `DELETE /api/v1/hub/stations/{station_id}`: removes the station, its
/// token and its stored address. The collected sessions stay. A station
/// that mDNS finds again comes back without a pairing. After an error of
/// the disk the station stays in the list, so the user can remove it again.
pub async fn remove(
    State(state): State<AppState>,
    Path(station_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let discovery = Arc::clone(discovery(&state)?);
    if discovery.station(&station_id).is_none() {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "the hub does not list this station",
        ));
    }
    let id = station_id.clone();
    write_files(discovery, move |discovery| {
        discovery.tokens.unpair(&id)?;
        write(discovery, Some(&id))
    })
    .await?;
    tracing::info!(%station_id, "hub removed a station");
    Ok(Json(json!({"station_id": station_id, "removed": true})))
}

/// `GET /api/v1/hub/stations/{station_id}/targets/{target_id}`: the target
/// definition of the lane. The hub does not know a custom target of a
/// station (FR-HUB-004, FR-SCO-008).
pub async fn target(
    State(state): State<AppState>,
    Path((station_id, target_id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let discovery = Arc::clone(discovery(&state)?);
    let valid = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_';
    if target_id.is_empty() || !target_id.bytes().all(valid) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_args",
            "a target id has only the characters a to z, 0 to 9 and _",
        ));
    }
    let path = format!("/api/v1/targets/{target_id}");
    match lane_json(&discovery, &station_id, &path, discovery.limits).await? {
        (200, target) if target.is_object() => Ok(Json(target)),
        (404, _) => Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "the station does not have this target",
        )),
        _ => Err(api_error(Failure::Answer("status"))),
    }
}

/// The most bytes of a session with all its shots.
const MAX_SESSION_BYTES: usize = 16 * 1024 * 1024;

/// `GET /api/v1/hub/stations/{station_id}/session`: the session of the lane
/// with all its shots. A `state` message has only the last shots
/// (FR-NET-010), and the ranking needs all (FR-HUB-009).
pub async fn session(
    State(state): State<AppState>,
    Path(station_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let discovery = Arc::clone(discovery(&state)?);
    let limits = hub_client::Limits {
        body_bytes: MAX_SESSION_BYTES,
        ..discovery.limits
    };
    match lane_json(&discovery, &station_id, "/api/v1/session", limits).await? {
        (200, session) if session.is_object() => Ok(Json(session)),
        _ => Err(api_error(Failure::Answer("status"))),
    }
}

/// Reads `path` from a paired station.
async fn lane_json(
    discovery: &Discovery,
    station_id: &str,
    path: &str,
    limits: hub_client::Limits,
) -> Result<(u16, Value), ApiError> {
    let token = discovery.tokens.token(station_id).ok_or_else(|| {
        ApiError::new(
            StatusCode::CONFLICT,
            "not_paired",
            "the hub is not paired with this station",
        )
    })?;
    let (address, authority) = crate::hub_identity::address(discovery, station_id).await?;
    let call = Call {
        bearer: Some(&token),
        ..Call::get(path)
    };
    hub_client::call(address, &authority, call, limits)
        .await
        .map_err(api_error)
}

/// Writes the manual stations to the file of `discovery`.
fn save(discovery: &Discovery) -> Result<(), String> {
    write(discovery, None)
}

/// [`save`] without the station `removed`. The station leaves the list after
/// the write and before the next write.
fn write(discovery: &Discovery, removed: Option<&str>) -> Result<(), String> {
    let _writer = hub_discovery::lock(&discovery.save);
    if let Some(path) = &discovery.file {
        write_file(discovery, path, removed)?;
    }
    if let Some(station_id) = removed {
        discovery.remove(station_id);
    }
    Ok(())
}

fn write_file(discovery: &Discovery, path: &FilePath, removed: Option<&str>) -> Result<(), String> {
    let stations = discovery
        .stations()
        .into_iter()
        .filter(|entry| entry.source == Source::Manual)
        .filter(|entry| removed != Some(entry.station_id.as_str()))
        .filter_map(|entry| {
            Some(Stored {
                url: entry.url?,
                station_id: entry.station_id,
                name: entry.name,
                lane: entry.lane,
                address: entry.address,
                port: entry.port,
            })
        })
        .collect();
    let file = StoredFile {
        schema: FILE_SCHEMA.to_owned(),
        stations,
    };
    let text = serde_json::to_string_pretty(&file).map_err(|error| error.to_string())?;
    discovery
        .damaged
        .set_aside(path)
        .and_then(|()| stored_file::replace(path, text.as_bytes(), stored_file::Access::Default))
        .map_err(|error| error.to_string())
}

/// The manual stations of `path`. A missing file gives none.
fn load(path: &FilePath) -> Result<Vec<Stored>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    let file: StoredFile = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    if file.schema != FILE_SCHEMA {
        return Err(format!(
            "unsupported schema `{}` (expected `{FILE_SCHEMA}`)",
            file.schema
        ));
    }
    Ok(file.stations)
}

/// Adds the stored manual stations as offline. The first check of
/// [`crate::hub_identity::watch`] then finds them. A load failure is
/// logged; the hub runs on (A10).
pub fn restore(discovery: &Discovery) {
    let Some(path) = &discovery.file else {
        return;
    };
    match load(path) {
        Ok(stored) => {
            for station in stored {
                discovery.restore(Entry::manual(
                    station.station_id,
                    station.name,
                    station.lane,
                    station.address,
                    station.port,
                    station.url,
                ));
            }
        }
        Err(error) => {
            discovery.damaged.mark();
            tracing::warn!(%error, path = %path.display(), "hub station list not loaded");
        }
    }
}
