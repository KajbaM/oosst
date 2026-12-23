//! The pairing of the hub with each station (FR-HUB-003, docs/17 §4.9,
//! ADR-023).
//!
//! - `POST /api/v1/hub/stations/{station_id}/pair` (`owner`) with
//!   `{pin}`: the hub sends the PIN that the station shows to `POST
//!   /api/v1/pairing/complete` of the station, with the station id of
//!   the hub as `client_id`. The station gives the role that its owner
//!   chose. The hub stores the client token for the station id in
//!   [`TOKENS_FILE`] in its data folder, so a restart needs no new PIN.
//! - [`watch`] checks each stored token every [`CHECK_INTERVAL`] with
//!   `GET /api/v1/pairing/me`. A station that answers 401 revoked the
//!   token: the hub deletes it, logs it (A10), and the station list shows
//!   the station with `paired` false ("Not paired").
//! - The tokens are secrets: the file is readable by the user only on
//!   Unix (mode 600), no log line has a token, and no answer of the hub
//!   has one.

use crate::{
    hub_client::{self, Call, Failure},
    hub_discovery::{self, lock, Discovery},
    hub_stations_api::{api_error, discovery},
    shooters_api::ApiError,
    AppState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    net::SocketAddr,
    path::{Path as FilePath, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

/// The file of the station tokens in the data folder of the hub.
pub const TOKENS_FILE: &str = "hub-tokens.v1.json";
/// The `schema` of [`TOKENS_FILE`] (A12).
pub const TOKENS_SCHEMA: &str = "oosst.hub_tokens.v1";
/// The time between two checks of the stored tokens.
pub const CHECK_INTERVAL: Duration = Duration::from_secs(15);
/// The client id of a hub without a station id.
const FALLBACK_CLIENT_ID: &str = "oosst-hub";
/// The client name of the hub on the station.
const CLIENT_NAME: &str = "OOSST hub";
/// The longest PIN and token that the hub accepts.
const MAX_SECRET: usize = 512;

/// The token of one station.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct StoredToken {
    station_id: String,
    client_id: String,
    role: String,
    token: String,
    paired_unix_ms: i64,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct TokensFile {
    schema: String,
    tokens: Vec<StoredToken>,
}

/// The station tokens of the hub, one for each station id.
#[derive(Default)]
pub struct Tokens {
    file: Option<PathBuf>,
    map: Mutex<BTreeMap<String, StoredToken>>,
    save: Mutex<()>,
}

impl Tokens {
    /// The tokens of `file`. A load failure is logged, and the hub starts
    /// without tokens (A10).
    pub fn open(file: PathBuf) -> Self {
        let map = match load(&file) {
            Ok(tokens) => tokens
                .into_iter()
                .map(|token| (token.station_id.clone(), token))
                .collect(),
            Err(error) => {
                tracing::warn!(%error, path = %file.display(), "hub station tokens not loaded");
                BTreeMap::new()
            }
        };
        Self {
            file: Some(file),
            map: Mutex::new(map),
            save: Mutex::new(()),
        }
    }

    /// True when the hub has a token for `station_id`.
    pub fn is_paired(&self, station_id: &str) -> bool {
        lock(&self.map).contains_key(station_id)
    }

    /// The token of `station_id`.
    pub fn token(&self, station_id: &str) -> Option<String> {
        lock(&self.map)
            .get(station_id)
            .map(|stored| stored.token.clone())
    }

    /// Stores `token` for `station_id` without a pairing (tests of the
    /// relay, FR-HUB-004).
    #[cfg(test)]
    pub fn insert_for_test(&self, station_id: &str, token: &str) {
        let stored = StoredToken {
            station_id: station_id.to_owned(),
            client_id: "hub-test".to_owned(),
            role: "coach".to_owned(),
            token: token.to_owned(),
            paired_unix_ms: 0,
        };
        if let Err(error) = self.insert(stored) {
            panic!("test token not stored: {error}");
        }
    }

    /// The station ids with a token.
    pub fn paired_ids(&self) -> Vec<String> {
        lock(&self.map).keys().cloned().collect()
    }

    fn insert(&self, stored: StoredToken) -> Result<(), String> {
        lock(&self.map).insert(stored.station_id.clone(), stored);
        self.store()
    }

    /// Deletes the token of `station_id` when it is still `token`. True
    /// when a token was deleted.
    fn remove(&self, station_id: &str, token: &str) -> Result<bool, String> {
        let removed = {
            let mut map = lock(&self.map);
            match map.get(station_id) {
                Some(stored) if stored.token == token => map.remove(station_id).is_some(),
                _ => false,
            }
        };
        if removed {
            self.store()?;
        }
        Ok(removed)
    }

    /// Writes the tokens to the file: a temporary file, then a rename.
    fn store(&self) -> Result<(), String> {
        let Some(path) = &self.file else {
            return Ok(());
        };
        let _writer = lock(&self.save);
        let file = TokensFile {
            schema: TOKENS_SCHEMA.to_owned(),
            tokens: lock(&self.map).values().cloned().collect(),
        };
        let text = serde_json::to_string_pretty(&file).map_err(|error| error.to_string())?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let temporary = path.with_extension("json.tmp");
        write_private(&temporary, text.as_bytes()).map_err(|error| error.to_string())?;
        std::fs::rename(&temporary, path).map_err(|error| error.to_string())
    }
}

/// Writes `bytes` to a new file that only the user can read on Unix.
fn write_private(path: &FilePath, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// The tokens of `path`. A missing file gives none.
fn load(path: &FilePath) -> Result<Vec<StoredToken>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    let file: TokensFile = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    if file.schema != TOKENS_SCHEMA {
        return Err(format!(
            "unsupported schema `{}` (expected `{TOKENS_SCHEMA}`)",
            file.schema
        ));
    }
    Ok(file.tokens)
}

/// The body of `POST /api/v1/hub/stations/{station_id}/pair`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PairBody {
    pin: String,
}

/// The address and the `Host` header of a listed station. An address
/// that is not local is refused and counted (ADR-023, A10).
pub(crate) fn station_address(
    discovery: &Discovery,
    station_id: &str,
) -> Result<(SocketAddr, String), ApiError> {
    let entry = discovery.station(station_id).ok_or_else(|| {
        ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "the hub does not list this station",
        )
    })?;
    if !hub_discovery::is_local_address(entry.address) {
        discovery.refused(entry.address, "pairing");
        return Err(api_error(Failure::NotLocal(entry.address)));
    }
    let address = SocketAddr::new(entry.address, entry.port);
    Ok((address, address.to_string()))
}

/// `POST /api/v1/hub/stations/{station_id}/pair` `{pin}` (FR-HUB-003).
pub async fn pair(
    State(state): State<AppState>,
    Path(station_id): Path<String>,
    Json(body): Json<PairBody>,
) -> Result<Json<Value>, ApiError> {
    let discovery = Arc::clone(discovery(&state)?);
    let pin = body.pin.trim();
    if pin.is_empty() || pin.len() > MAX_SECRET {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_args",
            "type the PIN of the station",
        )
        .with_details(json!({"field": "pin"})));
    }
    let (address, authority) = station_address(&discovery, &station_id)?;
    let client_id = state
        .network
        .station_id()
        .unwrap_or(FALLBACK_CLIENT_ID)
        .to_owned();
    let request = json!({"pin": pin, "client_id": client_id, "client_name": CLIENT_NAME});
    let call = Call {
        method: "POST",
        path: "/api/v1/pairing/complete",
        body: Some(&request),
        bearer: None,
    };
    let (status, answer) = hub_client::call(address, &authority, call, discovery.limits)
        .await
        .map_err(api_error)?;
    if !(200..300).contains(&status) {
        tracing::info!(%station_id, status, code = %answer["error"]["code"],
            "station refused the pairing of the hub");
        return Err(refusal(status, &answer));
    }
    let token = answer["client_token"]
        .as_str()
        .filter(|token| !token.is_empty() && token.len() <= MAX_SECRET)
        .ok_or_else(|| api_error(Failure::Answer("no_token")))?;
    let role = answer["role"].as_str().unwrap_or("coach").to_owned();
    let stored = StoredToken {
        station_id: station_id.clone(),
        client_id,
        role: role.clone(),
        token: token.to_owned(),
        paired_unix_ms: hub_discovery::now_unix_ms(),
    };
    let saved = Arc::clone(&discovery);
    match tokio::task::spawn_blocking(move || saved.tokens.insert(stored)).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => return Err(ApiError::internal(error)),
        Err(error) => return Err(ApiError::internal(error.to_string())),
    }
    tracing::info!(%station_id, %role, "hub paired with a station");
    Ok(Json(
        json!({"station_id": station_id, "paired": true, "role": role}),
    ))
}

/// The answer of the hub when the station refused the PIN.
fn refusal(status: u16, answer: &Value) -> ApiError {
    let code = answer["error"]["code"].as_str().unwrap_or("").to_owned();
    if status == 429 {
        return ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            "the station refused more PIN attempts for now; wait 1 s",
        );
    }
    if matches!(status, 400 | 401 | 404) {
        let message = match status {
            401 => "the PIN is wrong",
            404 => "the station has no open pairing: start one on the station",
            _ => "the station refused the pairing request",
        };
        return ApiError::new(StatusCode::CONFLICT, "pairing_refused", message)
            .with_details(json!({"station_status": status, "station_code": code,
                "remaining": answer["error"]["details"]["remaining"]}));
    }
    api_error(Failure::Answer("status"))
}

/// The result of one token check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// The station accepts the token.
    Valid,
    /// The station refused the token; the hub deleted it.
    Revoked,
    /// No token, no station entry, or no answer: nothing changed.
    Unknown,
}

/// Deletes `token` after the station refused it, so the list of the hub
/// shows the lane as not paired (FR-HUB-003, A10).
pub(crate) fn forget(discovery: &Discovery, station_id: &str, token: &str) {
    tracing::warn!(%station_id, "the station revoked the token of the hub: not paired");
    if let Err(error) = discovery.tokens.remove(station_id, token) {
        tracing::warn!(%station_id, %error, "revoked hub token not deleted from the file");
    }
}

/// Checks the token of `station_id` with `GET /api/v1/pairing/me`. A 401
/// deletes the token and logs it (A10).
pub async fn verify(discovery: &Discovery, station_id: &str) -> Check {
    let Some(token) = discovery.tokens.token(station_id) else {
        return Check::Unknown;
    };
    let Ok((address, authority)) = station_address(discovery, station_id) else {
        return Check::Unknown;
    };
    let call = Call {
        bearer: Some(&token),
        ..Call::get("/api/v1/pairing/me")
    };
    match hub_client::call(address, &authority, call, discovery.limits).await {
        Ok((200, _)) => Check::Valid,
        Ok((401, _)) => {
            forget(discovery, station_id, &token);
            Check::Revoked
        }
        Ok((status, _)) => {
            tracing::debug!(%station_id, status, "token check of the hub: unexpected status");
            Check::Unknown
        }
        Err(failure) => {
            tracing::debug!(%station_id, ?failure, "token check of the hub: no answer");
            Check::Unknown
        }
    }
}

/// Checks each stored token once.
pub async fn verify_all(discovery: &Discovery) -> BTreeMap<String, Check> {
    let mut checks = BTreeMap::new();
    for station_id in discovery.tokens.paired_ids() {
        let check = verify(discovery, &station_id).await;
        checks.insert(station_id, check);
    }
    checks
}

/// Checks the stored tokens every [`CHECK_INTERVAL`] in a task.
pub fn watch(discovery: Arc<Discovery>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(CHECK_INTERVAL);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            interval.tick().await;
            verify_all(&discovery).await;
        }
    });
}
