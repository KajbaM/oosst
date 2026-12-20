//! Collection of the finished sessions of the stations (FR-HUB-007,
//! docs/17 §4.9).
//!
//! Every [`INTERVAL`] the hub reads `GET /api/v1/history/sessions` of each
//! paired station with its station token. It downloads the `.oosst` file
//! (`GET /api/v1/history/sessions/{id}/export.oosst`) of each `ended` or
//! `recovered` session that its own library does not have, and imports it
//! with the import of FR-DATA-005 (conflict choice "ask"). The station keeps
//! its own copy. An import that gives `identical` changes nothing, and a
//! `conflict` (the library has the same session id with other content) is
//! logged and counted (A10); the hub does not try it again until it
//! restarts. The hub collects at most [`PER_PASS`] sessions of one station
//! in one pass, so a station with a long history does not hold the others.

use crate::history::archive::OnConflict;
use crate::hub_client::{self, Call, Failure, Limits};
use crate::hub_discovery::{self, Discovery};
use crate::AppState;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The time between two collection passes.
pub const INTERVAL: Duration = Duration::from_secs(10);

/// The most sessions of one station in one pass.
pub const PER_PASS: usize = 4;

/// The most bytes of a session file. The import route has the same limit.
pub const MAX_FILE_BYTES: usize = 1024 * 1024 * 1024;

/// The most bytes of the session list of a station.
const MAX_LIST_BYTES: usize = 16 * 1024 * 1024;

/// The session states that are finished.
const FINISHED: [&str; 2] = ["ended", "recovered"];

/// The collection counters of `GET /api/v1/hub/stations` (A10).
#[derive(Debug, Default)]
pub struct CollectStats {
    /// Sessions that the hub imported.
    imported: AtomicU64,
    /// Sessions that the library had with other content.
    conflicts: AtomicU64,
    /// Lists, downloads or imports that failed.
    failed: AtomicU64,
    /// `station_id/session_id` of each conflict, not tried again.
    skipped: Mutex<BTreeSet<String>>,
}

impl CollectStats {
    /// The `collect` object of `GET /api/v1/hub/stations`.
    pub fn json(&self) -> Value {
        json!({
            "imported": self.imported.load(Ordering::Relaxed),
            "conflicts": self.conflicts.load(Ordering::Relaxed),
            "failed": self.failed.load(Ordering::Relaxed),
        })
    }

    fn skipped(&self, key: &str) -> bool {
        hub_discovery::lock(&self.skipped).contains(key)
    }

    fn skip(&self, key: String) {
        hub_discovery::lock(&self.skipped).insert(key);
    }
}

/// The address, the `Host` header and the token of a paired station that
/// has a local address.
fn station(discovery: &Discovery, station_id: &str) -> Option<(SocketAddr, String, String)> {
    let entry = discovery.station(station_id)?;
    if !hub_discovery::is_local_address(entry.address) {
        discovery.refused(entry.address, "collect");
        return None;
    }
    let token = discovery.tokens.token(station_id)?;
    let address = SocketAddr::new(entry.address, entry.port);
    Some((address, address.to_string(), token))
}

/// The ids of the finished sessions of a session list.
fn finished(list: &Value) -> Vec<String> {
    list.as_array()
        .map(|sessions| {
            sessions
                .iter()
                .filter(|session| {
                    session["status"]
                        .as_str()
                        .is_some_and(|status| FINISHED.contains(&status))
                })
                .filter_map(|session| session["id"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// True when the library of the hub has the session `id`.
async fn known(state: &AppState, id: &str) -> Result<bool, String> {
    let Some(history) = state.history.clone() else {
        return Err("the hub has no library".to_owned());
    };
    let id = id.to_owned();
    tokio::task::spawn_blocking(move || history.session(&id))
        .await
        .map_err(|error| error.to_string())?
        .map(|session| session.is_some())
}

/// One collection pass over the paired stations. Returns the number of
/// imported sessions.
pub async fn collect_once(state: &AppState, discovery: &Discovery) -> usize {
    let mut imported = 0;
    for station_id in discovery.tokens.paired_ids() {
        imported += collect_station(state, discovery, &station_id).await;
    }
    imported
}

async fn collect_station(state: &AppState, discovery: &Discovery, station_id: &str) -> usize {
    let Some((address, authority, token)) = station(discovery, station_id) else {
        return 0;
    };
    let stats = &discovery.collect;
    let limits = Limits {
        body_bytes: MAX_LIST_BYTES,
        ..discovery.limits
    };
    let call = Call {
        bearer: Some(&token),
        ..Call::get("/api/v1/history/sessions")
    };
    let list = match hub_client::call(address, &authority, call, limits).await {
        Ok((200, list)) => list,
        Ok((status, _)) => {
            stats.failed.fetch_add(1, Ordering::Relaxed);
            tracing::warn!(%station_id, status, "the station refused its session list to the hub");
            return 0;
        }
        Err(failure) => {
            tracing::debug!(%station_id, ?failure, "no session list from the station");
            return 0;
        }
    };
    let mut imported = 0;
    let mut tried = 0;
    for id in finished(&list) {
        if tried == PER_PASS {
            break;
        }
        let key = format!("{station_id}/{id}");
        if stats.skipped(&key) {
            continue;
        }
        match known(state, &id).await {
            Ok(true) => continue,
            Ok(false) => {}
            Err(error) => {
                stats.failed.fetch_add(1, Ordering::Relaxed);
                tracing::warn!(%error, "the hub cannot read its library: no collection");
                return imported;
            }
        }
        tried += 1;
        match collect_session(state, (address, &authority, &token), &id).await {
            Ok(status) if status == "conflict" => {
                stats.conflicts.fetch_add(1, Ordering::Relaxed);
                stats.skip(key);
                tracing::warn!(%station_id, session_id = %id,
                    "the hub library has this session with other content: not collected");
            }
            Ok(status) => {
                if status != "identical" {
                    stats.imported.fetch_add(1, Ordering::Relaxed);
                    imported += 1;
                }
                tracing::info!(%station_id, session_id = %id, %status, "hub collected a session");
            }
            Err(error) => {
                stats.failed.fetch_add(1, Ordering::Relaxed);
                tracing::warn!(%station_id, session_id = %id, %error, "hub did not collect a session");
            }
        }
    }
    imported
}

/// Downloads and imports one session. Returns the import status.
async fn collect_session(
    state: &AppState,
    (address, authority, token): (SocketAddr, &str, &str),
    id: &str,
) -> Result<String, String> {
    let path = format!("/api/v1/history/sessions/{id}/export.oosst");
    let call = Call {
        bearer: Some(token),
        ..Call::get(&path)
    };
    let limits = Limits {
        connect: Duration::from_secs(3),
        total: Duration::from_secs(300),
        body_bytes: MAX_FILE_BYTES,
    };
    let (status, body) = hub_client::call_raw(address, authority, call, limits)
        .await
        .map_err(|failure| match failure {
            Failure::Timeout => "the station did not send the file in time".to_owned(),
            other => format!("{other:?}"),
        })?;
    if status != 200 {
        return Err(format!("the station answered {status} to the export"));
    }
    let body = body.ok_or("the session file is larger than 1 GiB")?;
    match crate::archive_api::import_bytes(state, body, OnConflict::Ask).await {
        Ok(answer) => Ok(answer["status"].as_str().unwrap_or("imported").to_owned()),
        Err(error) if error.code() == "conflict" => Ok("conflict".to_owned()),
        Err(error) => Err(error.message().to_owned()),
    }
}

/// Runs a collection pass every [`INTERVAL`] in a task.
pub fn watch(state: AppState, discovery: Arc<Discovery>) {
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(INTERVAL);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticks.tick().await;
            collect_once(&state, &discovery).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_hub_007_collects_only_finished_sessions() {
        let list = json!([
            {"id": "a", "status": "ended"},
            {"id": "b", "status": "running"},
            {"id": "c", "status": "recovered"},
            {"id": "d", "status": "discarded"},
            {"status": "ended"}
        ]);
        assert_eq!(finished(&list), ["a", "c"]);
        assert!(finished(&json!({"sessions": []})).is_empty());
    }
}
