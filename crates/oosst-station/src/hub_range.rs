//! Range commands of the hub (FR-HUB-005, docs/17 §4.9).
//!
//! `POST /api/v1/hub/range/command` `{station_ids, name, args}` sends one
//! session command to each selected lane at the same time. Each lane
//! station stays the single writer of its session (A5): the hub sends the
//! command over the REST API of the station with its station token, and
//! the station applies or refuses it.
//!
//! - `session.new` goes to `POST /api/v1/session` with `args` as the body.
//! - `session.start`, `session.phase.next`, `session.pause`,
//!   `session.resume` and `session.end` go to `POST
//!   /api/v1/session/action` `{name, args}`.
//!
//! `session.new` also takes `shooters` `{station_id: name}` (FR-HUB-008):
//! the hub finds or makes a shooter with this name in its own library and
//! sends its id and its name to the lane as `shooter` (docs/17 §4.4).
//!
//! The hub sends the requests in parallel, one task for each lane. The
//! answer gives the result of each lane in the order of `station_ids`,
//! with the times on the monotonic clock of the hub from the start of the
//! command: `sent_us` before the connection, `answered_us` at the answer.
//! A lane applies the command between these two times, so `spread_us`
//! (the latest answer minus the earliest send of the lanes that applied
//! the command) is an upper limit of the time between the starts of the
//! lanes. A lane that the hub does not send to (not listed, not local, not
//! paired) and a lane that refuses the command have `ok` false with the
//! code and the message (A10).
//!
//! A lane has at most one command of the hub in flight (FR-HUB-021): two
//! requests on two connections could arrive in the wrong order. While a
//! lane still owes an answer, the hub does not send it the next command
//! (`lane_busy`), so one silent lane does not hold the other lanes.

use crate::history::shooters::ShooterPatch;
use crate::hub_client::{self, Call, Failure, Limits};
use crate::hub_discovery::{self, Discovery};
use crate::hub_stations_api::discovery;
use crate::shooters_api::ApiError;
use crate::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use bytes::Bytes;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The session commands that the hub sends to a lane (FR-HUB-005).
pub const COMMANDS: [&str; 6] = [
    "session.new",
    "session.start",
    "session.phase.next",
    "session.pause",
    "session.resume",
    "session.end",
];

/// The most lanes of one range command.
pub const MAX_LANES: usize = 64;

/// The most bytes of a refusal message that the hub keeps.
const MAX_MESSAGE: usize = 500;

/// `POST /api/v1/hub/range/command`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RangeCommand {
    station_ids: Vec<String>,
    name: String,
    #[serde(default)]
    args: Value,
    /// The name of the shooter of a lane, only for `session.new`.
    #[serde(default)]
    shooters: BTreeMap<String, String>,
}

/// The range command counters of `GET /api/v1/hub/stations` (A10).
#[derive(Debug, Default)]
pub struct RangeStats {
    /// Range commands that the hub sent.
    commands: AtomicU64,
    /// Lanes that applied a command.
    applied: AtomicU64,
    /// Lanes that refused a command, or that the hub did not send to.
    refused: AtomicU64,
    /// Lanes that did not answer, or gave an answer that is not valid.
    failed: AtomicU64,
    /// The lanes that did not answer the last command yet (FR-HUB-021).
    waiting: Mutex<BTreeSet<String>>,
}

/// The one command in flight of a lane. The drop frees the lane, also
/// when the browser closes the request.
struct InFlight {
    discovery: Arc<Discovery>,
    station_id: String,
}

impl InFlight {
    /// None while the lane still owes the answer of an earlier command.
    fn begin(discovery: &Arc<Discovery>, station_id: &str) -> Option<Self> {
        let free = hub_discovery::lock(&discovery.range.waiting).insert(station_id.to_owned());
        free.then(|| Self {
            discovery: Arc::clone(discovery),
            station_id: station_id.to_owned(),
        })
    }
}

impl Drop for InFlight {
    fn drop(&mut self) {
        hub_discovery::lock(&self.discovery.range.waiting).remove(&self.station_id);
    }
}

impl RangeStats {
    /// The `range` object of `GET /api/v1/hub/stations`.
    pub fn json(&self) -> Value {
        json!({
            "commands": self.commands.load(Ordering::Relaxed),
            "applied": self.applied.load(Ordering::Relaxed),
            "refused": self.refused.load(Ordering::Relaxed),
            "failed": self.failed.load(Ordering::Relaxed),
        })
    }
}

fn invalid(field: &str, message: &str) -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "invalid_args", message)
        .with_details(json!({ "field": field }))
}

/// Checks the body and gives the station path and the station body.
fn request(body: &RangeCommand) -> Result<(&'static str, Value), ApiError> {
    if !COMMANDS.contains(&body.name.as_str()) {
        return Err(invalid(
            "name",
            "the hub sends only session.new, session.start, session.phase.next, session.pause, session.resume and session.end",
        ));
    }
    if body.station_ids.is_empty() || body.station_ids.len() > MAX_LANES {
        return Err(invalid("station_ids", "select from 1 to 64 lanes"));
    }
    let unique: BTreeSet<&String> = body.station_ids.iter().collect();
    if unique.len() != body.station_ids.len() {
        return Err(invalid(
            "station_ids",
            "each lane can be selected only once",
        ));
    }
    let args = match &body.args {
        Value::Null => json!({}),
        Value::Object(_) => body.args.clone(),
        _ => return Err(invalid("args", "args must be an object")),
    };
    Ok(if body.name == "session.new" {
        ("/api/v1/session", args)
    } else {
        (
            "/api/v1/session/action",
            json!({"name": body.name, "args": args}),
        )
    })
}

/// The checked shooter names of the lanes (FR-HUB-008).
fn names(body: &RangeCommand) -> Result<BTreeMap<&str, String>, ApiError> {
    if !body.shooters.is_empty() && body.name != "session.new" {
        return Err(invalid("shooters", "only session.new takes shooters"));
    }
    let mut names = BTreeMap::new();
    for (station_id, name) in &body.shooters {
        if !body.station_ids.contains(station_id) {
            return Err(invalid(
                "shooters",
                "each shooter must be on a selected lane",
            ));
        }
        let name =
            ShooterPatch::named(name).map_err(|error| invalid("shooters", &error.message))?;
        names.insert(station_id.as_str(), name);
    }
    Ok(names)
}

/// The station body of a lane with the shooter `name`: `payload` with the
/// shooter of the hub library (FR-HUB-008).
async fn with_shooter(state: &AppState, payload: &Value, name: String) -> Result<Value, ApiError> {
    let history = state.history.as_ref().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "unavailable",
            "the library of the hub is not available",
        )
    })?;
    let row = history
        .writer()
        .shooter_named(name)
        .await
        .map_err(ApiError::internal)?;
    let mut payload = payload.clone();
    payload["shooter"] = json!({"id": row["id"], "name": row["name"]});
    Ok(payload)
}

/// A lane that the hub can send to.
struct Lane {
    index: usize,
    token: String,
    in_flight: InFlight,
}

/// The lane `station_id`, or the result of a lane that the hub does not
/// send to.
fn lane(discovery: &Arc<Discovery>, index: usize, station_id: &str) -> Result<Lane, Value> {
    let not_sent = |code: &str, message: &str| {
        json!({"station_id": station_id, "ok": false, "status": null,
            "error": {"code": code, "message": message}})
    };
    let Some(entry) = discovery.station(station_id) else {
        return Err(not_sent("not_found", "the hub does not list this station"));
    };
    if !hub_discovery::is_local_address(entry.address) {
        discovery.refused(entry.address, "range");
        return Err(not_sent(
            "not_local",
            "the hub connects only to loopback, private and link-local addresses",
        ));
    }
    let Some(token) = discovery.tokens.token(station_id) else {
        return Err(not_sent(
            "not_paired",
            "the hub is not paired with this station",
        ));
    };
    let Some(in_flight) = InFlight::begin(discovery, station_id) else {
        return Err(not_sent(
            "lane_busy",
            "the lane did not answer the last command yet",
        ));
    };
    Ok(Lane {
        index,
        token,
        in_flight,
    })
}

fn micros(duration: Duration) -> i64 {
    i64::try_from(duration.as_micros()).unwrap_or(i64::MAX)
}

/// The text of `body`, at most [`MAX_MESSAGE`] bytes.
fn text(body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body);
    let text = text.trim();
    let mut end = text.len().min(MAX_MESSAGE);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

/// The code of a station refusal without a JSON error (docs/17 §3.7).
fn status_code(status: u16) -> &'static str {
    match status {
        400 | 422 => "invalid_args",
        401 => "not_paired",
        403 => "not_allowed",
        404 => "not_found",
        409 => "invalid_state",
        503 => "unavailable",
        _ => "station_error",
    }
}

/// The result of one lane from the station answer.
fn outcome(status: u16, body: Option<&Bytes>) -> (bool, Value) {
    let json: Value = body
        .and_then(|body| serde_json::from_slice(body).ok())
        .unwrap_or(Value::Null);
    if (200..300).contains(&status) {
        let mut result = json!({});
        if let Some(session) = json["status"].as_str() {
            result["session_status"] = json!(session);
        }
        if let Some(id) = json["session_id"].as_str().or(json["id"].as_str()) {
            result["session_id"] = json!(id);
        }
        return (true, result);
    }
    let error = match json["error"]["code"].as_str() {
        Some(code) => json!({
            "code": code,
            "message": json["error"]["message"].as_str().map_or_else(String::new, |message| text(message.as_bytes())),
        }),
        None => json!({
            "code": status_code(status),
            "message": body.map_or_else(String::new, |body| text(body)),
        }),
    };
    (false, json!({ "error": error }))
}

/// `POST /api/v1/hub/range/command` (FR-HUB-005).
pub async fn command(
    State(state): State<AppState>,
    Json(body): Json<RangeCommand>,
) -> Result<Json<Value>, ApiError> {
    let discovery = Arc::clone(discovery(&state)?);
    let (path, payload) = request(&body)?;
    let mut names = names(&body)?;
    let payload = Arc::new(payload);
    let mut lanes: Vec<Value> = vec![Value::Null; body.station_ids.len()];
    let mut ready = Vec::new();
    for (index, station_id) in body.station_ids.iter().enumerate() {
        match lane(&discovery, index, station_id) {
            Ok(lane) => {
                let payload = match names.remove(station_id.as_str()) {
                    Some(name) => Arc::new(with_shooter(&state, &payload, name).await?),
                    None => Arc::clone(&payload),
                };
                ready.push((lane, payload));
            }
            Err(result) => {
                discovery.range.refused.fetch_add(1, Ordering::Relaxed);
                tracing::info!(%station_id, name = %body.name,
                    code = %result["error"]["code"], "range command not sent to a lane");
                lanes[index] = result;
            }
        }
    }
    discovery.range.commands.fetch_add(1, Ordering::Relaxed);
    let limits: Limits = discovery.limits;
    let start = Instant::now();
    let mut tasks = tokio::task::JoinSet::new();
    for (lane, payload) in ready {
        let discovery = Arc::clone(&discovery);
        let station_id = body.station_ids[lane.index].clone();
        tasks.spawn(async move {
            // Until the answer or the time-out.
            let _in_flight = lane.in_flight;
            // The command goes only to the station that the user selected.
            let found = crate::hub_identity::recent_address(&discovery, &station_id).await;
            let (address, authority) = match found {
                Ok(found) => found,
                Err(error) => {
                    let error = json!({"code": error.code(), "message": error.message()});
                    return (lane.index, start.elapsed(), start.elapsed(), Err(error));
                }
            };
            let sent = start.elapsed();
            let call = Call {
                method: "POST",
                path,
                body: Some(&payload),
                bearer: Some(&lane.token),
            };
            let answer = hub_client::call_raw(address, &authority, call, limits).await;
            (
                lane.index,
                sent,
                start.elapsed(),
                answer.map_err(failure_json),
            )
        });
    }
    let mut earliest: Option<i64> = None;
    let mut latest: Option<i64> = None;
    while let Some(joined) = tasks.join_next().await {
        let (index, sent, answered, answer) =
            joined.map_err(|error| ApiError::internal(error.to_string()))?;
        let station_id = &body.station_ids[index];
        let (sent, answered) = (micros(sent), micros(answered));
        let mut result =
            json!({"station_id": station_id, "sent_us": sent, "answered_us": answered});
        match answer {
            Ok((status, answer)) => {
                let (ok, fields) = outcome(status, answer.as_ref());
                result["ok"] = json!(ok);
                result["status"] = json!(status);
                if let (Value::Object(fields), Some(map)) = (fields, result.as_object_mut()) {
                    map.extend(fields);
                }
                if ok {
                    discovery.range.applied.fetch_add(1, Ordering::Relaxed);
                    earliest = Some(earliest.map_or(sent, |time| time.min(sent)));
                    latest = Some(latest.map_or(answered, |time| time.max(answered)));
                } else {
                    discovery.range.refused.fetch_add(1, Ordering::Relaxed);
                    tracing::info!(%station_id, name = %body.name, status,
                        code = %result["error"]["code"], "lane refused the range command");
                }
            }
            Err(error) => {
                discovery.range.failed.fetch_add(1, Ordering::Relaxed);
                tracing::warn!(%station_id, name = %body.name, code = %error["code"],
                    "lane did not answer the range command");
                result["ok"] = json!(false);
                result["status"] = Value::Null;
                result["error"] = error;
            }
        }
        lanes[index] = result;
    }
    let applied = lanes.iter().filter(|lane| lane["ok"] == true).count();
    let spread = earliest.zip(latest).map(|(from, to)| to - from);
    Ok(Json(json!({
        "name": body.name,
        "applied": applied,
        "spread_us": spread,
        "lanes": lanes,
    })))
}

/// The `error` of a lane that did not answer.
fn failure_json(failure: Failure) -> Value {
    let (code, message) = match failure {
        Failure::Timeout => (
            "station_timeout",
            "the station did not answer in time".to_owned(),
        ),
        Failure::Unreachable(reason) => (
            "station_unreachable",
            format!("the hub did not reach the station: {reason}"),
        ),
        Failure::NotLocal(_) => (
            "not_local",
            "the hub connects only to loopback, private and link-local addresses".to_owned(),
        ),
        Failure::Invalid(reason) => ("station_invalid_answer", reason),
        Failure::Answer(reason) => ("station_invalid_answer", reason.to_owned()),
    };
    json!({"code": code, "message": message})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(name: &str, ids: &[&str], args: Value) -> RangeCommand {
        RangeCommand {
            station_ids: ids.iter().map(|id| (*id).to_owned()).collect(),
            name: name.to_owned(),
            args,
            shooters: BTreeMap::new(),
        }
    }

    #[test]
    fn fr_hub_008_shooters_belong_to_selected_lanes_of_a_new_session() {
        let with = |name: &str, station: &str, shooter: &str| {
            let mut body = body(name, &["s-1", "s-2"], Value::Null);
            body.shooters.insert(station.into(), shooter.into());
            body
        };
        let good = with("session.new", "s-2", " Ana ");
        assert_eq!(
            names(&good).expect("names"),
            BTreeMap::from([("s-2", "Ana".to_owned())])
        );
        for refused in [
            with("session.start", "s-1", "Ana"),
            with("session.new", "s-9", "Ana"),
            with("session.new", "s-1", "  "),
        ] {
            let error = names(&refused).expect_err("refused");
            assert_eq!(error.code(), "invalid_args", "{refused:?}");
        }
    }

    #[test]
    fn fr_hub_005_range_command_maps_to_the_station_routes() {
        let (path, payload) =
            request(&body("session.new", &["s-1"], json!({"title": "Match"}))).expect("new");
        assert_eq!(
            (path, payload),
            ("/api/v1/session", json!({"title": "Match"}))
        );
        let (path, payload) =
            request(&body("session.start", &["s-1", "s-2"], Value::Null)).expect("start");
        assert_eq!(path, "/api/v1/session/action");
        assert_eq!(payload, json!({"name": "session.start", "args": {}}));
        for refused in [
            body("shot.undo", &["s-1"], Value::Null),
            body("session.discard", &["s-1"], Value::Null),
            body("session.start", &[], Value::Null),
            body("session.start", &["s-1", "s-1"], Value::Null),
            body("session.start", &["s-1"], json!([1])),
        ] {
            assert!(request(&refused).is_err(), "{refused:?}");
        }
    }

    #[test]
    fn fr_hub_005_lane_outcome_keeps_the_reason_of_the_station() {
        let (ok, result) = outcome(200, Some(&Bytes::from_static(br#"{"status":"running"}"#)));
        assert!(ok);
        assert_eq!(result, json!({"session_status": "running"}));
        // A snapshot that is larger than the body limit is still applied.
        assert_eq!(outcome(200, None), (true, json!({})));
        let (ok, result) = outcome(409, Some(&Bytes::from_static(b"no session to start")));
        assert!(!ok);
        assert_eq!(
            result,
            json!({"error": {"code": "invalid_state", "message": "no session to start"}})
        );
        let refusal =
            br#"{"error":{"code":"not_allowed","message":"viewer cannot run session.start"}}"#;
        let (_, result) = outcome(403, Some(&Bytes::from_static(refusal)));
        assert_eq!(result["error"]["code"], "not_allowed");
        assert_eq!(
            result["error"]["message"],
            "viewer cannot run session.start"
        );
        let long = "é".repeat(400);
        assert!(text(long.as_bytes()).len() <= MAX_MESSAGE);
    }
}
