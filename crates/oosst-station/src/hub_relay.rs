//! The relay of the station streams to the browser clients of the hub
//! (FR-HUB-004, `multi-station-hub` design decision 2).
//!
//! `GET /api/v1/hub/stations/{station_id}/ws` upgrades a browser client of
//! the hub. For each browser client the hub opens one WebSocket to the
//! station (`/api/v1/ws`) with the station token of the hub (FR-HUB-003).
//! Thus each browser client has its own sequence numbers, replay and `gap`
//! messages of the station (A6), and two browser clients get the same
//! stream. The relay:
//! - connects only to a listed station on a loopback, private or
//!   link-local address (ADR-023), with the connect time-out of the hub
//!   client;
//! - sends the `hello` of the browser with the station token in place of
//!   the token of the browser;
//! - sends only `hello`, `subscribe`, `unsubscribe`, `ping`,
//!   `snapshot.get`, `preview.config` and `client.perf` to the station:
//!   they read or change only the stream of that client. It refuses each other message, for
//!   example `cmd`, with `ack` `not_allowed`, because the station token
//!   must not give the role of the hub to each browser client. The range
//!   commands of FR-HUB-005 use the REST routes of the hub;
//! - sends each station message to the browser without a change. It does
//!   not buffer: a slow browser makes the station queue of that client
//!   full, and the station sends `gap` (A6);
//! - closes the browser socket with code 1013 and the reason "station
//!   connection lost" when the station socket closes or fails. The browser
//!   connects again and resumes with `hello.data.resume`.
//!
//! The counters are in `relay` of `GET /api/v1/hub/stations` (A10).

use crate::hub_discovery::Discovery;
use crate::hub_stations_api::discovery;
use crate::paired_clients::Paired;
use crate::shooters_api::ApiError;
use crate::AppState;
use axum::extract::ws::{CloseFrame, Message, WebSocket};
use axum::extract::{Path, State, WebSocketUpgrade};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Extension;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio_tungstenite::tungstenite;

/// The messages of a browser client that the relay sends to the station.
const FORWARDED: [&str; 7] = [
    "hello",
    "subscribe",
    "unsubscribe",
    "ping",
    "snapshot.get",
    "preview.config",
    "client.perf",
];

/// The close code when the station connection fails or closes ("try
/// again later", RFC 6455 §7.4.1).
pub const LOST_CODE: u16 = 1013;

/// The close reason when the station connection fails or closes.
pub const LOST_REASON: &str = "station connection lost";

/// The counters of the relay (A10).
#[derive(Default)]
pub struct RelayStats {
    /// Browser clients that the relay connected to a station.
    connections: AtomicU64,
    /// Browser clients that are connected now.
    open: AtomicU64,
    /// Station connections that failed or closed while the browser client
    /// was connected.
    lost: AtomicU64,
    /// Browser messages that the relay refused.
    refused: AtomicU64,
}

impl RelayStats {
    /// The `relay` object of `GET /api/v1/hub/stations`.
    pub fn json(&self) -> Value {
        json!({
            "connections": self.connections.load(Ordering::Relaxed),
            "open": self.open.load(Ordering::Relaxed),
            "lost": self.lost.load(Ordering::Relaxed),
            "refused_messages": self.refused.load(Ordering::Relaxed),
        })
    }
}

/// Counts an open browser client for as long as it lives.
struct OpenGuard(Arc<Discovery>);

impl Drop for OpenGuard {
    fn drop(&mut self) {
        self.0.relay.open.fetch_sub(1, Ordering::Relaxed);
    }
}

/// `GET /api/v1/hub/stations/{station_id}/ws` (FR-HUB-004).
pub async fn handler(
    State(state): State<AppState>,
    Path(station_id): Path<String>,
    paired: Option<Extension<Paired>>,
    upgrade: WebSocketUpgrade,
) -> Response {
    let (discovery, address, token) = match target(&state, &station_id).await {
        Ok(target) => target,
        Err(error) => return error.into_response(),
    };
    // The station connection opens before the upgrade. A browser socket
    // that is open thus means a connected lane, also when the computer of
    // the station is off and the connect runs into its time-out.
    let upgrade = upgrade
        .max_message_size(crate::ws::MAX_MESSAGE)
        .max_frame_size(crate::ws::MAX_MESSAGE);
    match connect(address, &token, &discovery).await {
        Ok(station) => upgrade.on_upgrade(move |mut socket| async move {
            let paired = paired.map(|client| client.0);
            tokio::select! {
                () = relay(&mut socket, discovery, &station_id, station, token) => {}
                // The hub, not the station, refuses this browser client.
                () = state.pairing.clients().revoked(paired.as_ref()) => {
                    tracing::info!(%station_id, "hub relay: the owner revoked the client");
                    crate::ws::close_revoked(socket).await;
                }
            }
        }),
        Err(error) => {
            discovery.relay.lost.fetch_add(1, Ordering::Relaxed);
            tracing::warn!(%station_id, %error, "hub relay: no station connection");
            ApiError::new(
                StatusCode::BAD_GATEWAY,
                "station_unreachable",
                "the station does not answer",
            )
            .into_response()
        }
    }
}

/// The station address and the station token, or the API error.
async fn target(
    state: &AppState,
    station_id: &str,
) -> Result<(Arc<Discovery>, SocketAddr, String), ApiError> {
    let discovery = Arc::clone(discovery(state)?);
    let token = discovery.tokens.token(station_id);
    if token.is_none() && discovery.station(station_id).is_some() {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "not_paired",
            "the hub is not paired with this station: pair it with the PIN of the station",
        ));
    }
    let (address, _) = crate::hub_identity::address(&discovery, station_id)
        .await
        .inspect_err(|_| {
            discovery.relay.lost.fetch_add(1, Ordering::Relaxed);
        })?;
    Ok((discovery, address, token.unwrap_or_default()))
}

/// Relays the messages between the browser socket and the station socket.
async fn relay(
    browser: &mut WebSocket,
    discovery: Arc<Discovery>,
    station_id: &str,
    station: StationSocket,
    token: String,
) {
    discovery.relay.connections.fetch_add(1, Ordering::Relaxed);
    discovery.relay.open.fetch_add(1, Ordering::Relaxed);
    let _open = OpenGuard(Arc::clone(&discovery));
    let (mut to_station, mut from_station) = station.split();
    loop {
        tokio::select! {
            message = browser.recv() => match message {
                Some(Ok(Message::Text(text))) => {
                    match from_browser(text.as_str(), &token) {
                        Ok(forward) => {
                            if to_station.send(tungstenite::Message::text(forward)).await.is_err() {
                                break;
                            }
                        }
                        Err(refusal) => {
                            discovery.relay.refused.fetch_add(1, Ordering::Relaxed);
                            tracing::debug!(%station_id, "hub relay refused a browser message");
                            if let Some(ack) = refusal {
                                if browser.send(Message::text(ack)).await.is_err() {
                                    return;
                                }
                            }
                        }
                    }
                }
                Some(Ok(Message::Binary(_))) => {
                    discovery.relay.refused.fetch_add(1, Ordering::Relaxed);
                }
                // Axum answers a ping of the browser.
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(Message::Close(_)) | Err(_)) | None => {
                    let _ = to_station.close().await;
                    return;
                }
            },
            message = from_station.next() => {
                let forward = match message {
                    Some(Ok(tungstenite::Message::Text(text))) => {
                        if refuses_token(text.as_str()) {
                            crate::hub_pairing::forget(&discovery, station_id, &token);
                            break;
                        }
                        Message::text(text.as_str())
                    }
                    Some(Ok(tungstenite::Message::Binary(bytes))) => Message::Binary(bytes),
                    // Tungstenite answers a ping of the station.
                    Some(Ok(tungstenite::Message::Ping(_) | tungstenite::Message::Pong(_)
                        | tungstenite::Message::Frame(_))) => continue,
                    Some(Ok(tungstenite::Message::Close(_)) | Err(_)) | None => break,
                };
                if browser.send(forward).await.is_err() {
                    let _ = to_station.close().await;
                    return;
                }
            }
        }
    }
    discovery.relay.lost.fetch_add(1, Ordering::Relaxed);
    tracing::info!(%station_id, "hub relay: the station connection closed");
    close_lost(browser).await;
}

/// True for a station message that ends the pairing of the hub: `error`
/// with the code `revoked` or `unauthorized` (FR-NET-006). It is about the
/// station token of the hub. The browser would read it as a revoke of its
/// own hub token and leave the hub.
fn refuses_token(text: &str) -> bool {
    // Most messages are not an `error`: do not parse them. A backslash can
    // hide the code, for example `"\u0072evoked"`.
    if !text.contains("\"revoked\"") && !text.contains("\"unauthorized\"") && !text.contains('\\') {
        return false;
    }
    serde_json::from_str::<Value>(text).is_ok_and(|message| {
        message["type"] == "error"
            && matches!(
                message["data"]["code"].as_str(),
                Some("revoked" | "unauthorized")
            )
    })
}

/// Closes the browser socket with [`LOST_CODE`] and [`LOST_REASON`].
async fn close_lost(browser: &mut WebSocket) {
    let frame = CloseFrame {
        code: LOST_CODE,
        reason: LOST_REASON.into(),
    };
    let _ = browser.send(Message::Close(Some(frame))).await;
}

type StationSocket = tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>;

/// Opens the WebSocket of the station with the station token, within the
/// connect and total time-outs of the hub client.
async fn connect(
    address: SocketAddr,
    token: &str,
    discovery: &Discovery,
) -> Result<StationSocket, String> {
    let limits = discovery.limits;
    let stream = tokio::time::timeout(limits.connect, tokio::net::TcpStream::connect(address))
        .await
        .map_err(|_| format!("no connection to {address} in {:?}", limits.connect))?
        .map_err(|error| format!("no connection to {address}: {error}"))?;
    crate::network::no_send_delay(&stream);
    let request = tungstenite::http::Request::builder()
        .uri(format!("ws://{address}/api/v1/ws"))
        .header("Host", address.to_string())
        .header("Authorization", format!("Bearer {token}"))
        .header("Connection", "Upgrade")
        .header("Upgrade", "websocket")
        .header("Sec-WebSocket-Version", "13")
        .header(
            "Sec-WebSocket-Key",
            tungstenite::handshake::client::generate_key(),
        )
        .body(())
        .map_err(|error| format!("bad station request: {error}"))?;
    let (socket, _) = tokio::time::timeout(
        limits.total,
        tokio_tungstenite::client_async(request, stream),
    )
    .await
    .map_err(|_| format!("no WebSocket answer from {address} in {:?}", limits.total))?
    .map_err(|error| format!("WebSocket of {address} refused: {error}"))?;
    Ok(socket)
}

/// The text to send to the station for a browser message, or the refusal
/// with the `ack` to send back. A `hello` gets the station token.
fn from_browser(text: &str, token: &str) -> Result<String, Option<String>> {
    let Ok(mut message) = serde_json::from_str::<Value>(text) else {
        return Err(None);
    };
    let kind = message
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !FORWARDED.contains(&kind) {
        let ack = json!({"type": "ack", "id": message.get("id"), "data": {"ok": false,
            "error": {"code": "not_allowed",
                "message": "the hub relays only the station streams; send range commands to the hub"}}});
        return Err(Some(ack.to_string()));
    }
    if kind == "hello" {
        match message.get_mut("data") {
            Some(Value::Object(data)) => {
                data.insert("token".to_owned(), json!(token));
            }
            _ => return Err(None),
        }
    }
    Ok(message.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_hub_003_the_relay_reads_a_refused_station_token() {
        let message = |kind: &str, code: &str| {
            json!({"type": kind, "id": null, "data": {"code": code}}).to_string()
        };
        assert!(refuses_token(&message("error", "revoked")));
        assert!(refuses_token(&message("error", "unauthorized")));
        assert!(!refuses_token(&message("error", "not_allowed")));
        assert!(!refuses_token(&message("sound", "revoked")));
        assert!(!refuses_token("\"revoked\""));
    }

    #[test]
    fn fr_hub_004_relay_swaps_the_hello_token_and_refuses_commands() {
        let hello = json!({"type": "hello", "data": {"protocol": "oosst.v1", "client_id": "b-1",
            "token": "browser-token", "want": ["aim"]}});
        let sent: Value = serde_json::from_str(
            &from_browser(&hello.to_string(), "station-token").expect("hello"),
        )
        .expect("json");
        assert_eq!(sent["data"]["token"], "station-token");
        assert_eq!(sent["data"]["client_id"], "b-1");
        let ping = json!({"type": "ping", "id": "p", "data": {"t0": 1}}).to_string();
        assert_eq!(from_browser(&ping, "t"), Ok(ping.clone()));
        let snapshot = json!({"type": "snapshot.get"}).to_string();
        assert_eq!(from_browser(&snapshot, "t"), Ok(snapshot.clone()));
        let cmd = json!({"type": "cmd", "id": "r-1", "data": {"name": "session.pause"}});
        let ack: Value = serde_json::from_str(
            &from_browser(&cmd.to_string(), "t")
                .expect_err("refused")
                .expect("ack"),
        )
        .expect("json");
        assert_eq!(ack["id"], "r-1");
        assert_eq!(ack["data"]["error"]["code"], "not_allowed");
        assert_eq!(from_browser("not json", "t"), Err(None));
        assert_eq!(from_browser(r#"{"type":"hello"}"#, "t"), Err(None));
    }

    #[test]
    fn fr_hub_004_a_hidden_refusal_code_does_not_reach_the_browser() {
        for text in [
            r#"{"type":"error","data":{"code":"revoked"}}"#,
            r#"{"type":"error","data":{"code":"\u0072evoked"}}"#,
            r#"{"type":"error","data":{"code":"unauthori\u007aed"}}"#,
        ] {
            assert!(refuses_token(text), "{text}");
        }
        for text in [
            r#"{"type":"error","data":{"code":"invalid_args","message":"a \"b\""}}"#,
            r#"{"type":"state","data":{"title":"\"revoked\""}}"#,
        ] {
            assert!(!refuses_token(text), "{text}");
        }
    }
}
