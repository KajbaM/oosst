//! WebSocket endpoint `/api/v1/ws` speaking `oosst.v1` (docs/17 §3).
//!
//! Implements FR-NET-002 (handshake, subscriptions, resume and gaps on top
//! of `crate::hub`, and `cmd` through `crate::session_api`), FR-NET-005 (`ping`/`pong` clock sync and `client.perf`
//! reports, docs/17 §3.8), FR-EXT-005 (`sensor.announce` validation) and the
//! protocol part of FR-DET-009 (`spike_delay`, `aim.retract`). One task per
//! client: it sends what the hub queued for that client and handles the
//! client's messages; it never touches session state (A5). A `cmd` goes to
//! the session actor as a message.

use crate::{
    access::{self, Paired, Role},
    camera::debug::{DebugClient, DebugMode},
    hub::{Body, ClientHandle, Connect, Hub, Outgoing, Subscribe, ALL},
    pairing::same_digest,
    protocol::{self, PROTOCOL},
    AppState,
};
use axum::{
    extract::{
        ws::{Message, Utf8Bytes, WebSocket},
        Extension, State, WebSocketUpgrade,
    },
    response::Response,
};
use serde_json::{json, Value};
use std::{collections::BTreeMap, time::Duration, time::Instant};

/// A client must greet within this time (docs/17 §3.2).
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_NAME_CHARS: usize = 64;
/// The most channels that one client can name (NFR-SEC-003). The station
/// has fewer channels.
const MAX_CHANNELS: usize = 64;
/// `client.perf` fields kept for diagnostics (docs/17 §3.8 plus additive
/// `rtt_ms`, `offset_ms`, `gaps`, `aim_received`, `reconnects`).
const PERF_FIELDS: [&str; 9] = [
    "e2e_p50_ms",
    "e2e_p95_ms",
    "render_fps",
    "dropped_render_frames",
    "rtt_ms",
    "offset_ms",
    "gaps",
    "aim_received",
    "reconnects",
];

/// The longest message of a client (NFR-REL-016). A command has some
/// kilobytes; larger documents go through the REST API.
pub(crate) const MAX_MESSAGE: usize = 256 * 1024;

/// The route layer (`access::check`) puts the role of the peer in the
/// request, and the paired client of a token (FR-NET-003).
pub async fn handler(
    State(state): State<AppState>,
    Extension(role): Extension<Role>,
    paired: Option<Extension<Paired>>,
    upgrade: WebSocketUpgrade,
) -> Response {
    let paired = paired.map(|Extension(paired)| paired);
    upgrade
        .max_message_size(MAX_MESSAGE)
        .max_frame_size(MAX_MESSAGE)
        .on_upgrade(move |socket| serve(socket, state, role, paired))
}

/// A parsed `hello` (docs/17 §3.2).
#[derive(Debug)]
struct Hello {
    client_id: String,
    client_name: String,
    want: Vec<String>,
    spike_delay: bool,
    aim_json: bool,
    resume: Option<(Option<String>, BTreeMap<String, u64>)>,
    /// The client token of a paired client (docs/17 §3.2).
    token: Option<String>,
}

type Refusal = (&'static str, String);

fn short_string(value: Option<&Value>, field: &str) -> Result<Option<String>, Refusal> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) if text.chars().count() <= MAX_NAME_CHARS => {
            Ok(Some(text.clone()))
        }
        Some(_) => Err((
            "invalid_args",
            format!("{field} must be a string of at most {MAX_NAME_CHARS} characters"),
        )),
    }
}

fn parse_hello(message: &Value) -> Result<Hello, Refusal> {
    if message.get("type").and_then(Value::as_str) != Some("hello") {
        return Err(("hello_required", "the first message must be `hello`".into()));
    }
    let data = message.get("data").cloned().unwrap_or(Value::Null);
    let protocol = data.get("protocol").and_then(Value::as_str).unwrap_or("");
    if protocol != PROTOCOL {
        return Err((
            "protocol_mismatch",
            format!("station speaks {PROTOCOL}, client asked for `{protocol}`"),
        ));
    }
    let named = |list: Option<&Value>| match list {
        Some(Value::Array(items)) => items.len(),
        Some(Value::Object(items)) => items.len(),
        _ => 0,
    };
    let resumed = data.get("resume").and_then(|resume| resume.get("from_seq"));
    if named(data.get("want")).max(named(resumed)) > MAX_CHANNELS {
        return Err(("invalid_args", too_many_channels()));
    }
    let want = match data.get("want") {
        None | Some(Value::Null) => vec![ALL.to_owned()],
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                short_string(Some(item), "want[]")?
                    .ok_or(("invalid_args", "want[] must be strings".into()))
            })
            .collect::<Result<_, _>>()?,
        Some(_) => {
            return Err((
                "invalid_args",
                "want must be an array of channel names".into(),
            ))
        }
    };
    let spike_delay = match data.get("spike_delay") {
        None | Some(Value::Null) => true,
        Some(Value::Bool(value)) => *value,
        Some(_) => return Err(("invalid_args", "spike_delay must be a boolean".into())),
    };
    let aim_json = match data.get("aim_encoding").and_then(Value::as_str) {
        None | Some("binary") => false,
        Some("json") => true,
        Some(other) => {
            return Err((
                "invalid_args",
                format!("aim_encoding `{other}` is not binary or json"),
            ))
        }
    };
    let resume = match data.get("resume") {
        None | Some(Value::Null) => None,
        Some(resume) => {
            let epoch = short_string(resume.get("epoch"), "resume.epoch")?;
            let mut from = BTreeMap::new();
            for (ch, seq) in resume
                .get("from_seq")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                let seq = seq.as_u64().ok_or((
                    "invalid_args",
                    format!("resume.from_seq.{ch} must be an unsigned integer"),
                ))?;
                from.insert(ch.clone(), seq);
            }
            Some((epoch, from))
        }
    };
    Ok(Hello {
        client_id: short_string(data.get("client_id"), "client_id")?
            .unwrap_or_else(|| format!("anonymous-{}", uuid::Uuid::now_v7())),
        client_name: short_string(data.get("client_name"), "client_name")?.unwrap_or_default(),
        want,
        spike_delay,
        aim_json,
        resume,
        token: short_string(data.get("token"), "token")?,
    })
}

fn too_many_channels() -> String {
    format!("a client can have at most {MAX_CHANNELS} channels")
}

fn error_message(id: Option<&Value>, code: &str, message: &str) -> Utf8Bytes {
    Utf8Bytes::from(
        json!({"type": "error", "id": id, "data": {"code": code, "message": message}}).to_string(),
    )
}

/// Waits for the next text frame (answering pings); `None` when closed.
async fn next_text(socket: &mut WebSocket) -> Option<String> {
    loop {
        match socket.recv().await? {
            Ok(Message::Text(text)) => return Some(text.as_str().to_owned()),
            Ok(Message::Binary(_)) => return Some(String::new()),
            Ok(Message::Ping(payload)) => socket.send(Message::Pong(payload)).await.ok()?,
            Ok(Message::Pong(_)) => {}
            Ok(Message::Close(_)) | Err(_) => return None,
        }
    }
}

async fn refuse(mut socket: WebSocket, code: &str, message: &str) {
    tracing::info!(code, message, "WebSocket client refused");
    let _ = socket
        .send(Message::Text(error_message(None, code, message)))
        .await;
    let _ = socket.send(Message::Close(None)).await;
}

/// Closes the socket of a revoked client with `error` `revoked`
/// (FR-NET-006).
pub(crate) async fn close_revoked(socket: WebSocket) {
    refuse(socket, "revoked", "the owner revoked this client").await;
}

async fn serve(mut socket: WebSocket, state: AppState, role: Role, paired: Option<Paired>) {
    let _guard = state.stats.client();
    let hello = match tokio::time::timeout(HELLO_TIMEOUT, next_text(&mut socket)).await {
        Ok(Some(text)) => serde_json::from_str::<Value>(&text)
            .map_err(|_| {
                (
                    "hello_required",
                    "the first message must be a JSON `hello`".to_owned(),
                )
            })
            .and_then(|message| parse_hello(&message)),
        Ok(None) => return,
        Err(_) => Err((
            "hello_timeout",
            format!("no hello within {} s", HELLO_TIMEOUT.as_secs()),
        )),
    };
    let hello = match hello {
        Ok(hello) => hello,
        Err((code, message)) => return refuse(socket, code, &message).await,
    };
    // One socket has one token: the hello token of a paired client must
    // be the token of the upgrade request (FR-NET-003). A loopback owner
    // has no paired client; its token is not read.
    if let (Some(paired), Some(token)) = (&paired, &hello.token) {
        let same = state
            .pairing
            .clients()
            .authenticate(token)
            .filter(|client| same_digest(&client.token_hash, &paired.token_hash));
        match same {
            Some(client) => access::record_seen(&state, &client),
            None => {
                let message = "the hello token is not the client token of this connection";
                return refuse(socket, "unauthorized", message).await;
            }
        }
    }
    let hub = state.hub.clone();
    let fallback = if hub.has_session_state() {
        None
    } else {
        crate::session_snapshot_value(&state).await
    };
    let now = hub.station_us(Instant::now());
    let session_t_us = hub.session_offset_us().map(|offset| now - offset);
    // The lane settings apply live (FR-PAR-019): read them at each hello.
    let lane = crate::network::lane(&state.app_settings.current().station);
    let station_id = state.network.station_id().map(str::to_owned);
    let config = hub.config().clone();
    let (aim_json, spike_delay, want) = (hello.aim_json, hello.spike_delay, hello.want.clone());
    let client_id = hello.client_id.clone();
    let epoch = hub.epoch().to_owned();
    let client = hub.connect(
        Connect {
            client_id: hello.client_id,
            client_name: hello.client_name,
            want: hello.want,
            spike_delay,
            resume: hello.resume,
            fallback_session: fallback,
            paired: paired.as_ref().map(|client| client.client_id.clone()),
            role,
        },
        |channels, snapshot| {
            json!({"type": "welcome", "data": {
                "protocol": PROTOCOL,
                "server_version": env!("CARGO_PKG_VERSION"),
                "core_version": oosst_core::VERSION,
                "role": role,
                "permissions": access::permissions(role),
                "client_id": client_id,
                "station": {"name": lane.name, "id": station_id, "lane_number": lane.number},
                "epoch": epoch,
                "clock": {"session_id": snapshot["session"]["session_id"], "t_us": session_t_us, "station_us": now},
                "channels": channels,
                "want": want,
                "spike_delay": spike_delay,
                "binary_codes": protocol::binary_codes(role),
                "aim_encoding": if aim_json { "json" } else { "binary" },
                "limits": {"aim_buffer_s": config.aim_retention.as_secs(),
                    "buffer_messages": config.other_max_entries,
                    "client_queue_bytes": config.client_queue_bytes},
                "snapshot": snapshot}})
            .to_string()
        },
    );
    // A revoke or a new pairing of the same client between the token
    // check and `connect` did not see this socket. Check that the token
    // of the upgrade is still the token of the client (FR-NET-006).
    if paired.as_ref().is_some_and(|client| {
        !state
            .pairing
            .clients()
            .is_current(&client.client_id, &client.token_hash)
    }) {
        drop(client);
        return close_revoked(socket).await;
    }
    // The client's preview debug mode; dropping it disarms (FR-DET-012).
    let debug = state.camera_settings.tracking.debug.client();
    loop {
        tokio::select! {
            () = client.notified() => {
                if flush(&mut socket, &hub, &client, aim_json, &state).await.is_err() { break; }
                if hub.is_revoked(&client) {
                    let _ = socket.send(Message::Close(None)).await;
                    break;
                }
            }
            incoming = socket.recv() => match incoming {
                // A revoked socket runs no command.
                Some(Ok(_)) if hub.is_revoked(&client) => {}
                Some(Ok(Message::Text(text))) => {
                    if handle_text(&mut socket, &state, role, &hub, &client, &debug, text.as_str()).await.is_err() { break; }
                }
                Some(Ok(Message::Binary(bytes))) => {
                    let reply = match protocol::classify_client_frame(&bytes) {
                        Ok(code) => error_message(None, "not_implemented",
                            &format!("sensor channel {code:#04x} is reserved in v1 (docs/18)")),
                        Err(message) => error_message(None, "invalid_frame", &message),
                    };
                    state.stats.client_frame_rejected();
                    if socket.send(Message::Text(reply)).await.is_err() { break; }
                }
                Some(Ok(Message::Ping(payload))) => {
                    if socket.send(Message::Pong(payload)).await.is_err() { break; }
                }
                Some(Ok(Message::Pong(_))) => {}
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
            }
        }
    }
}

/// Sends everything the hub queued: JSON text frames as stored, runs of
/// consecutive aim samples of one episode as binary batches (§3.5.1).
async fn flush(
    socket: &mut WebSocket,
    hub: &Hub,
    client: &ClientHandle,
    aim_json: bool,
    state: &AppState,
) -> Result<(), axum::Error> {
    let (items, spike_delay) = hub.drain(client);
    let mut index = 0;
    while index < items.len() {
        let Outgoing::Entry(entry) = &items[index] else {
            if let Outgoing::Control(text) = &items[index] {
                socket.send(Message::Text(text.clone())).await?;
            }
            index += 1;
            continue;
        };
        match &entry.body {
            Body::Json(text) => {
                socket.send(Message::Text(text.clone())).await?;
                state.stats.event_sent();
                index += 1;
            }
            Body::Frame(bytes) => {
                socket.send(Message::Binary(bytes.clone())).await?;
                state.stats.event_sent();
                index += 1;
            }
            Body::Aim { .. } if aim_json => {
                let text = entry.to_json(spike_delay).to_string();
                socket.send(Message::Text(Utf8Bytes::from(text))).await?;
                state.stats.event_sent();
                index += 1;
            }
            Body::Aim { episode, .. } => {
                let mut records = Vec::new();
                while let Some(Outgoing::Entry(next)) = items.get(index) {
                    match &next.body {
                        Body::Aim {
                            record,
                            episode: next_episode,
                            ..
                        } if next_episode == episode
                            && next.seq == entry.seq + records.len() as u64
                            && records.len() < protocol::AIM_BATCH_MAX =>
                        {
                            records.push(next.effective(*record, spike_delay));
                            index += 1;
                        }
                        _ => break,
                    }
                }
                let mut bytes = Vec::new();
                protocol::encode_aim_batch(entry.seq, *episode, &records, &mut bytes);
                socket.send(Message::Binary(bytes.into())).await?;
                for _ in &records {
                    state.stats.event_sent();
                }
            }
        }
    }
    Ok(())
}

fn subscription(data: &Value) -> Result<Subscribe, String> {
    let ch = data
        .get("ch")
        .and_then(Value::as_str)
        .filter(|ch| !ch.is_empty() && ch.chars().count() <= MAX_NAME_CHARS)
        .ok_or("ch must be a channel name")?;
    let from_seq = match data.get("from_seq") {
        None | Some(Value::Null) => None,
        Some(seq) => Some(seq.as_u64().ok_or("from_seq must be an unsigned integer")?),
    };
    let spike_delay = match data.get("spike_delay") {
        None | Some(Value::Null) => None,
        Some(value) => Some(value.as_bool().ok_or("spike_delay must be a boolean")?),
    };
    Ok(Subscribe {
        ch: ch.to_owned(),
        from_seq,
        epoch: data.get("epoch").and_then(Value::as_str).map(str::to_owned),
        spike_delay,
    })
}

/// Keeps the known numeric `client.perf` fields (FR-NET-005).
fn sanitize_perf(data: &Value) -> Option<Value> {
    let fields: serde_json::Map<String, Value> = PERF_FIELDS
        .iter()
        .filter_map(|key| {
            let value = data.get(*key)?.as_f64().filter(|v| v.is_finite())?;
            ((*key == "offset_ms") || value >= 0.0).then(|| ((*key).to_owned(), json!(value)))
        })
        .collect();
    (!fields.is_empty()).then_some(Value::Object(fields))
}

fn ack(id: Option<&Value>, result: Result<Value, (&str, String)>) -> String {
    match result {
        Ok(result) => json!({"type": "ack", "id": id, "data": {"ok": true, "result": result}}),
        Err((code, message)) => {
            json!({"type": "ack", "id": id, "data": {"ok": false, "error": {"code": code, "message": message}}})
        }
    }
    .to_string()
}

async fn handle_text(
    socket: &mut WebSocket,
    state: &AppState,
    role: Role,
    hub: &Hub,
    client: &ClientHandle,
    debug: &DebugClient<'_>,
    text: &str,
) -> Result<(), axum::Error> {
    let received = hub.station_us(Instant::now());
    let Ok(message) = serde_json::from_str::<Value>(text) else {
        return socket
            .send(Message::Text(error_message(
                None,
                "invalid_json",
                "messages must be JSON objects",
            )))
            .await;
    };
    let id = message.get("id");
    let data = message.get("data").cloned().unwrap_or(Value::Null);
    match message.get("type").and_then(Value::as_str).unwrap_or("") {
        "ping" => {
            // Sent directly (not queued) so t2 is the real send time.
            let t2 = hub.station_us(Instant::now());
            let pong = json!({"type": "pong", "id": id, "data": {"t0": data.get("t0"), "t1": received, "t2": t2,
                "session_offset_us": hub.session_offset_us()}});
            return socket
                .send(Message::Text(Utf8Bytes::from(pong.to_string())))
                .await;
        }
        "subscribe" => {
            let result = subscription(&data)
                .map_err(|message| ("invalid_args", message))
                .and_then(|sub| {
                    if !protocol::channel_exists_for(&sub.ch, role) {
                        let message = "only the owner can subscribe to this channel";
                        Err(("not_allowed", message.to_owned()))
                    } else if hub.other_subscriptions(client, &sub.ch) >= MAX_CHANNELS {
                        Err(("invalid_args", too_many_channels()))
                    } else {
                        Ok(hub.subscribe(client, &sub))
                    }
                });
            hub.push_control(client, ack(id, result));
        }
        "unsubscribe" => {
            let result = match data.get("ch").and_then(Value::as_str) {
                Some(ch) => {
                    if ch == crate::hub::PREVIEW {
                        debug.set(DebugMode::Raw);
                    }
                    hub.unsubscribe(client, ch);
                    Ok(json!({"ch": ch}))
                }
                None => Err(("invalid_args", "ch must be a channel name".to_owned())),
            };
            hub.push_control(client, ack(id, result));
        }
        "preview.config" => {
            // Only `debug` is applied; the HTTP preview keeps its rate
            // and size (docs/17 §3.5.3).
            let mode = match data.get("debug") {
                None | Some(Value::Null) => Some(DebugMode::Raw),
                Some(value) => value.as_str().and_then(DebugMode::parse),
            };
            let result = match mode {
                Some(mode) => {
                    debug.set(mode);
                    Ok(json!({"debug": mode.name()}))
                }
                None => Err((
                    "invalid_args",
                    "debug must be raw, roi, edges+fit, mask or all".to_owned(),
                )),
            };
            hub.push_control(client, ack(id, result));
        }
        "snapshot.get" => hub.push_snapshot(client, id.cloned()),
        "client.perf" => match sanitize_perf(&data) {
            Some(perf) => hub.record_perf(client, perf),
            None => {
                let error = error_message(
                    id,
                    "invalid_args",
                    "client.perf carries no known numeric field",
                );
                return socket.send(Message::Text(error)).await;
            }
        },
        "sensor.announce" => {
            let error = match protocol::validate_sensor_announce(&data) {
                Ok(announce) => error_message(
                    id,
                    "not_implemented",
                    &format!(
                        "sensor stream {} is reserved in oosst.v1",
                        announce.stream_kind
                    ),
                ),
                Err(message) => error_message(id, "invalid_args", &message),
            };
            return socket.send(Message::Text(error)).await;
        }
        "cmd" => {
            // The session actor runs the command (A5). This client waits
            // for the reply, so its commands run in the order it sent them.
            let result = match data.get("name").and_then(Value::as_str) {
                Some(name) => {
                    let args = data.get("args").cloned().unwrap_or(Value::Null);
                    let client_name = hub.client_name(client);
                    crate::session_api::command(state, role, &client_name, name.to_owned(), args)
                        .await
                        .map_err(|error| (error.code, error.message))
                }
                None => Err(("invalid_args", "name must be a command name".to_owned())),
            };
            hub.push_control(client, ack(id, result));
        }
        "hello" => {
            return socket
                .send(Message::Text(error_message(
                    id,
                    "already_greeted",
                    "hello was already accepted",
                )))
                .await;
        }
        other => {
            let error = error_message(
                id,
                "unknown_type",
                &format!("unknown message type `{other}`"),
            );
            return socket.send(Message::Text(error)).await;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "ws_tests.rs"]
mod tests;
