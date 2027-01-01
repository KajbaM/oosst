//! Pairing REST handlers (FR-NET-003, docs/17 §2 and §4.8, ADR-012).
//!
//! - `POST /api/v1/pairing/start` (owner) `{role: coach|viewer}`: gives
//!   `role`, `pin`, `qr_payload`, `qr_svg` and `expires_at`.
//! - `DELETE /api/v1/pairing` (owner): ends the open pairing (FR-NET-014).
//! - `POST /api/v1/pairing/complete` (public) `{pin|one_time_token,
//!   client_id, client_name}`: gives `client_token`, `role` and
//!   `client_id`, and sets the token cookie (FR-NET-015).
//! - `GET /api/v1/pairing/clients` (owner): the paired clients.
//! - `DELETE /api/v1/pairing/clients/{client_id}` (owner): revoke.
//! - `GET /api/v1/pairing/claim` (public): `{open, closes_in_s}`.
//! - `POST /api/v1/pairing/claim` (public) `{client_id, client_name}`:
//!   the owner claim of a `--headless` station (Q-PI-4). 201 with
//!   `client_token`, `role` `owner` and `client_id`, and the cookie
//!   of the token; 409 `claim_closed` when no claim is possible.
//!
//! The pairing events go on the `log` channel (FR-UI-004):
//! `pairing.paired`, `pairing.ended` (5 wrong PINs or tokens) and
//! `pairing.revoked`.
//!
//! Each `complete` request first passes the attempt limit of its IP
//! address. Then the station checks the body and the credential. The
//! responses have `Cache-Control: no-store`. No log line has a PIN or a
//! token.

use crate::{
    access::Role,
    history::{self, paired::NewClient},
    paired_clients::Stored,
    pairing::{ClaimRefusal, Credential, Granted, Refusal},
    security::Policy,
    shooters_api::ApiError,
    AppState, ServerEvent,
};
use axum::{
    extract::{ConnectInfo, Path, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::Arc,
    time::{Duration, Instant},
};

/// The largest `complete` body. The route is public.
pub(crate) const MAX_BODY: usize = 4096;
/// The longest `client_id` and `client_name`, in characters.
const MAX_NAME: usize = 64;
/// The life of the token cookie: 1 year. The browser keeps the
/// cookie after a restart. Revoke refuses it at once (docs/17 §2).
pub const COOKIE_MAX_AGE_S: u32 = 31_536_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartRequest {
    role: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompleteRequest {
    pin: Option<String>,
    one_time_token: Option<String>,
    client_id: String,
    client_name: String,
}

fn invalid(field: &str, message: &str) -> ApiError {
    let mut error = ApiError::new(StatusCode::BAD_REQUEST, "invalid_args", message);
    error.details = json!({ "field": field });
    error
}

/// A JSON response that no cache keeps.
fn secret(body: Value) -> Response {
    let mut response = Json(body).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// The host of the QR payload: `network.qr_host` when the station has it,
/// else the first LAN host name of the rank order (`network::qr_host`),
/// else the `Host` of the request (it passed the guard).
fn qr_host(policy: &Policy, selected: Option<&str>, headers: &HeaderMap) -> String {
    crate::network::qr_host(policy.lan_hosts(), selected, policy.port())
        .0
        .or_else(|| {
            headers
                .get(header::HOST)
                .and_then(|host| host.to_str().ok())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "127.0.0.1".to_owned())
}

/// An SVG image of `text` (ADR-013).
pub fn qr_svg(text: &str) -> Result<String, ApiError> {
    let code = qrcode::QrCode::new(text.as_bytes())
        .map_err(|error| ApiError::internal(format!("QR code not made: {error}")))?;
    Ok(code
        .render::<qrcode::render::svg::Color<'_>>()
        .min_dimensions(256, 256)
        .build())
}

/// `POST /api/v1/pairing/start` (owner only).
pub async fn start(
    State(state): State<AppState>,
    role: Option<Extension<Role>>,
    policy: Option<Extension<Arc<Policy>>>,
    headers: HeaderMap,
    Json(request): Json<StartRequest>,
) -> Result<Response, ApiError> {
    // The route layer already checked the role; check it again (fail closed).
    if role.map(|Extension(role)| role) != Some(Role::Owner) {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "not_allowed",
            "only the owner starts a pairing",
        ));
    }
    let role = match request.role.as_str() {
        "coach" => Role::Coach,
        "viewer" => Role::Viewer,
        _ => return Err(invalid("role", "role must be coach or viewer")),
    };
    let settings = state.app_settings.current();
    let ttl_s = settings.network.pairing_ttl_s.max(1);
    let started = state
        .pairing
        .start(role, Duration::from_secs(u64::from(ttl_s)))
        .map_err(ApiError::internal)?;
    let selected = settings.network.qr_host.as_deref();
    let host = match policy {
        Some(Extension(policy)) => qr_host(&policy, selected, &headers),
        None => qr_host(&Policy::new(0, &[]), selected, &headers),
    };
    let payload = format!("http://{host}/pair#t={}", started.one_time_token);
    let svg = qr_svg(&payload)?;
    let expires_ms = u128::try_from(started.expires_unix_ms).unwrap_or(0);
    Ok(secret(json!({
        "role": started.role,
        "pin": started.pin,
        "qr_payload": payload,
        "qr_svg": svg,
        "expires_at": history::utc_from_unix_ms(expires_ms),
        "ttl_s": ttl_s,
    })))
}

/// `DELETE /api/v1/pairing` (owner, FR-NET-014): ends the open pairing.
/// `{ended}` is false when no pairing was open.
pub async fn cancel(State(state): State<AppState>) -> Json<Value> {
    Json(json!({ "ended": state.pairing.cancel() }))
}

/// Checks the `complete` body. A body that names a role is refused.
fn parse_complete(body: &[u8]) -> Result<(CompleteRequest, Credential), ApiError> {
    let value: Value =
        serde_json::from_slice(body).map_err(|_| invalid("body", "body must be JSON"))?;
    let Some(object) = value.as_object() else {
        return Err(invalid("body", "body must be a JSON object"));
    };
    if object.contains_key("role") {
        return Err(invalid(
            "role",
            "the owner chooses the role; a pairing request cannot name one",
        ));
    }
    let request: CompleteRequest =
        serde_json::from_value(value).map_err(|error| invalid("body", &error.to_string()))?;
    let credential = match (&request.pin, &request.one_time_token) {
        (Some(pin), None) => Credential::Pin(pin.clone()),
        (None, Some(token)) => Credential::OneTimeToken(token.clone()),
        _ => return Err(invalid("pin", "send pin or one_time_token")),
    };
    check_client(&request.client_id, &request.client_name)?;
    Ok((request, credential))
}

/// Checks `client_id` and `client_name` of a `complete` or `claim` body.
fn check_client(id: &str, name: &str) -> Result<(), ApiError> {
    if id.is_empty()
        || id.chars().count() > MAX_NAME
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err(invalid(
            "client_id",
            "client_id must have 1 to 64 letters, digits, - or _",
        ));
    }
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME || name.chars().any(char::is_control) {
        return Err(invalid(
            "client_name",
            "client_name must have 1 to 64 characters",
        ));
    }
    Ok(())
}

fn rate_limited() -> ApiError {
    ApiError::new(
        StatusCode::TOO_MANY_REQUESTS,
        "rate_limited",
        "one pairing attempt per second",
    )
}

/// `POST /api/v1/pairing/complete` (public).
pub async fn complete(State(state): State<AppState>, request: Request) -> Response {
    let mut response = complete_inner(state, request)
        .await
        .unwrap_or_else(IntoResponse::into_response);
    if response.status() == StatusCode::TOO_MANY_REQUESTS {
        response
            .headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from_static("1"));
    }
    response
}

async fn complete_inner(state: AppState, request: Request) -> Result<Response, ApiError> {
    let ip = peer_ip(&request);
    let cookie = crate::access::token_cookie(&request);
    if state.pairing.attempt(ip) == Err(Refusal::RateLimited) {
        tracing::info!(%ip, "pairing attempt refused: rate limit");
        return Err(rate_limited());
    }
    let body = axum::body::to_bytes(request.into_body(), MAX_BODY)
        .await
        .map_err(|_| invalid("body", "body too large"))?;
    let (request, credential) = parse_complete(&body)?;
    let store = crate::shooters_api::store(&state)?;
    // A pairing replaces the client of the same `client_id`. For the owner
    // of a headless station, it would leave the station without an owner
    // (FR-NET-012). The check comes first, so the pairing stays open.
    if state.pairing.clients().is_owner(&request.client_id) {
        tracing::info!(%ip, "pairing attempt refused: the device is the owner");
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "is_owner",
            "this device is the owner of the station; pair another device",
        ));
    }
    let granted = state
        .pairing
        .redeem(&credential)
        .map_err(|refusal| match refusal {
            Refusal::RateLimited => rate_limited(),
            Refusal::NoPairing => {
                ApiError::new(StatusCode::NOT_FOUND, "not_found", "no open pairing")
            }
            Refusal::Wrong { remaining, role } => {
                tracing::info!(%ip, remaining, "pairing attempt refused: wrong credential");
                if remaining == 0 {
                    publish(
                        &state,
                        "pairing.ended",
                        json!({"level": "warning",
                        "reason": "failures", "failures": crate::pairing::MAX_FAILURES,
                        "role": role, "client_name": request.client_name.trim(),
                        "ip": ip.to_canonical().to_string()}),
                    );
                }
                let mut error = ApiError::new(
                    StatusCode::UNAUTHORIZED,
                    "unauthorized",
                    if remaining == 0 {
                        "wrong PIN or token; the pairing ended"
                    } else {
                        "wrong PIN or token"
                    },
                );
                error.details = json!({ "remaining": remaining });
                error
            }
            Refusal::Random(message) => ApiError::internal(message),
        })?;
    store_client(
        &state,
        &store,
        granted,
        &request.client_id,
        &request.client_name,
        ip,
        &cookie,
    )
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClaimRequest {
    client_id: String,
    client_name: String,
}

/// The IP address of the socket peer. Without a peer address all such
/// requests share one attempt limit.
fn peer_ip(request: &Request) -> IpAddr {
    request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |peer| peer.0.ip())
}

/// `GET /api/v1/pairing/me` (public, FR-HUB-003): the paired client of
/// the `Authorization: Bearer` token, for each peer, also a loopback
/// peer, whose token the permission check does not read. A hub uses it
/// to find a revoked token. A missing, unknown or revoked token gets 401
/// `unauthorized`. The cookie is not read. The answer sets the token cookie
/// again: a browser with a token but without the cookie cannot open the
/// stream (FR-NET-015).
pub async fn me(State(state): State<AppState>, request: Request) -> Response {
    let token = crate::access::bearer(request.headers());
    let client = token
        .and_then(|token| state.pairing.clients().authenticate(token))
        .filter(|client| client.role != Role::Owner || state.pairing.clients().owner_allowed());
    match token.zip(client) {
        Some((token, client)) => {
            let mut response = secret(json!({
                "client_id": client.client_id,
                "client_name": client.client_name,
                "role": client.role.name(),
            }));
            if let Ok(cookie) = token_cookie(&crate::access::token_cookie(&request), token) {
                response.headers_mut().insert(header::SET_COOKIE, cookie);
            }
            response
        }
        None => {
            let mut response = ApiError::new(
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "the token is not a token of a paired client",
            )
            .with_details(state.pairing.clients().refusal(token))
            .into_response();
            response
                .headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            response
        }
    }
}

/// `GET /api/v1/pairing/claim` (public, FR-NET-003, Q-PI-4): `open` is
/// true while a client can claim the role `owner`. `closes_in_s` is the
/// time until the window closes, else `null`.
pub async fn claim_status(State(state): State<AppState>) -> Response {
    let left = state.pairing.claim_open();
    secret(json!({
        "open": left.is_some(),
        "closes_in_s": left.map(|left| left.as_secs()),
    }))
}

/// `POST /api/v1/pairing/claim` (public, FR-NET-003, Q-PI-4). The
/// attempt limit of the PIN applies first. Each claim and each refused
/// claim is counted in the diagnostics (A10).
pub async fn claim(State(state): State<AppState>, request: Request) -> Response {
    let mut response = claim_inner(&state, request)
        .await
        .unwrap_or_else(IntoResponse::into_response);
    if response.status() == StatusCode::TOO_MANY_REQUESTS {
        response
            .headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from_static("1"));
    }
    if response.status().is_success() {
        state.stats.owner_claimed();
    } else {
        state.stats.owner_claim_refused();
    }
    response
}

async fn claim_inner(state: &AppState, request: Request) -> Result<Response, ApiError> {
    let ip = peer_ip(&request);
    let cookie = crate::access::token_cookie(&request);
    if state.pairing.attempt(ip) == Err(Refusal::RateLimited) {
        tracing::info!(%ip, "owner claim refused: rate limit");
        return Err(rate_limited());
    }
    let body = axum::body::to_bytes(request.into_body(), MAX_BODY)
        .await
        .map_err(|_| invalid("body", "body too large"))?;
    let request: ClaimRequest = serde_json::from_slice(&body).map_err(|_| {
        invalid(
            "body",
            "body must be a JSON object with client_id and client_name only",
        )
    })?;
    check_client(&request.client_id, &request.client_name)?;
    let store = crate::shooters_api::store(state)?;
    let granted = state.pairing.claim().map_err(|refusal| match refusal {
        ClaimRefusal::Closed => {
            tracing::info!(%ip, "owner claim refused: closed");
            ApiError::new(
                StatusCode::CONFLICT,
                "claim_closed",
                "this station has an owner, or the time to claim it has ended",
            )
        }
        ClaimRefusal::Random(message) => ApiError::internal(message),
    })?;
    let stored = store_client(
        state,
        &store,
        granted,
        &request.client_id,
        &request.client_name,
        ip,
        &cookie,
    )
    .await;
    state.pairing.claim_done();
    let mut response = stored?;
    *response.status_mut() = StatusCode::CREATED;
    tracing::info!(client_id = %request.client_id, %ip, "owner claimed by a LAN client");
    Ok(response)
}

/// The `Set-Cookie` header of the cookie `name` with `token` (docs/17 §2).
fn token_cookie(name: &str, token: &str) -> Result<HeaderValue, header::InvalidHeaderValue> {
    HeaderValue::from_str(&format!(
        "{name}={token}; HttpOnly; SameSite=Strict; Path=/api/v1; Max-Age={COOKIE_MAX_AGE_S}"
    ))
}

/// Stores the client of `granted` in the library and in memory, sends
/// `pairing.paired` and gives the token response with the cookie.
async fn store_client(
    state: &AppState,
    store: &crate::history::HistoryStore,
    granted: Granted,
    client_id: &str,
    client_name: &str,
    ip: IpAddr,
    cookie_name: &str,
) -> Result<Response, ApiError> {
    let client_name = client_name.trim().to_owned();
    let utc = history::utc_from_unix_ms(u128::try_from(granted.unix_ms).unwrap_or(0));
    store
        .writer()
        .paired_client(NewClient {
            client_id: client_id.to_owned(),
            client_name: client_name.clone(),
            role: granted.role.name(),
            token_hash: granted.token_hash,
            utc: utc.clone(),
        })
        .await
        .map_err(|error| {
            tracing::warn!(%error, "paired client not stored");
            ApiError::internal("the paired client was not stored")
        })?;
    // The token works from now on (FR-NET-003). The old token of a known
    // `client_id` stops working, and its sockets close.
    let replaced = state.pairing.clients().insert(Stored {
        client_id: client_id.to_owned(),
        client_name: client_name.clone(),
        role: granted.role.name().to_owned(),
        token_hash: granted.token_hash,
        created_utc: utc.clone(),
        last_seen_utc: utc,
    });
    if replaced {
        state.hub.revoke(client_id);
    }
    publish(
        state,
        "pairing.paired",
        json!({"level": "info", "client_id": client_id,
            "client_name": client_name, "role": granted.role, "replaced": replaced}),
    );
    tracing::info!(
        client_id = %client_id,
        client_name = %client_name,
        role = granted.role.name(),
        %ip,
        "client paired"
    );
    let cookie = token_cookie(cookie_name, &granted.client_token)
        .map_err(|_| ApiError::internal("cookie not made"))?;
    let mut response = secret(json!({
        "client_token": granted.client_token,
        "role": granted.role,
        "client_id": client_id,
    }));
    response.headers_mut().insert(header::SET_COOKIE, cookie);
    Ok(response)
}

/// Sends a pairing event on the `log` channel (FR-UI-004). The owner
/// clients show it as a toast. An event has no PIN and no token. The
/// client names are private: only `owner` connections get the event
/// (`audience`). The other roles get a `withheld` message (docs/17 §3.5).
fn publish(state: &AppState, kind: &'static str, data: Value) {
    let t_us = state
        .hub
        .session_offset_us()
        .map_or(0, |offset| state.hub.station_us(Instant::now()) - offset);
    // No receiver only means that no hub runs yet.
    let _ = state.events.send(ServerEvent {
        kind,
        ch: "log",
        seq: 0,
        t_us,
        data,
        audience: crate::access::Class::Owner,
        text: None,
        frame: None,
        session_id: None,
    });
}

fn owner_only(role: Option<Extension<Role>>) -> Result<(), ApiError> {
    // The route layer already checked the role; check it again (fail closed).
    if role.map(|Extension(role)| role) == Some(Role::Owner) {
        return Ok(());
    }
    Err(ApiError::new(
        StatusCode::FORBIDDEN,
        "not_allowed",
        "only the owner manages pairing",
    ))
}

/// `GET /api/v1/pairing/clients` (owner only, FR-NET-006). The list comes
/// from memory; it has no token and no hash.
pub async fn clients(
    State(state): State<AppState>,
    role: Option<Extension<Role>>,
) -> Result<Response, ApiError> {
    owner_only(role)?;
    let sockets = state.hub.paired_sockets();
    let clients: Vec<Value> = state
        .pairing
        .clients()
        .list()
        .into_iter()
        .map(|mut client| {
            let id = client["client_id"].as_str().unwrap_or_default();
            client["connected"] = json!(sockets.get(id).copied().unwrap_or(0) > 0);
            client
        })
        .collect();
    Ok(secret(json!({ "clients": clients })))
}

/// `DELETE /api/v1/pairing/clients/{client_id}` (owner only, FR-NET-006).
/// The token stops working before the station answers: the station
/// removes it from memory, closes the sockets of the client and then
/// deletes the row.
pub async fn revoke(
    State(state): State<AppState>,
    role: Option<Extension<Role>>,
    Path(client_id): Path<String>,
) -> Result<Response, ApiError> {
    owner_only(role)?;
    let store = crate::shooters_api::store(&state)?;
    let known = state.pairing.clients().remove(&client_id);
    let closed = state.hub.revoke(&client_id);
    let stored = store
        .writer()
        .paired_delete(client_id.clone())
        .await
        .map_err(|error| {
            tracing::warn!(%error, %client_id, "paired client not deleted");
            ApiError::internal(
                "the client is revoked until the station stops, but it was not deleted",
            )
        })?;
    if known.is_none() && !stored {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "no paired client with this client_id",
        ));
    }
    tracing::info!(%client_id, closed, "paired client revoked");
    let (client_name, role) = known.map_or((None, None), |(name, role)| (Some(name), Some(role)));
    publish(
        &state,
        "pairing.revoked",
        json!({"level": "info", "client_id": client_id, "client_name": client_name,
            "role": role, "closed_sockets": closed}),
    );
    Ok(secret(
        json!({"client_id": client_id, "closed_sockets": closed}),
    ))
}
