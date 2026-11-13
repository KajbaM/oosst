//! Pairing REST handlers (FR-NET-003, docs/17 §2 and §4.8, ADR-012).
//!
//! - `POST /api/v1/pairing/start` (owner) `{role: coach|viewer}`: gives
//!   `role`, `pin`, `qr_payload`, `qr_svg` and `expires_at`.
//! - `POST /api/v1/pairing/complete` (public) `{pin|one_time_token,
//!   client_id, client_name}`: gives `client_token`, `role` and
//!   `client_id`, and sets the cookie `oosst_token`.
//!
//! Each `complete` request first passes the attempt limit of its IP
//! address. Then the station checks the body and the credential. The
//! responses have `Cache-Control: no-store`. No log line has a PIN or a
//! token.

use crate::{
    access::Role,
    history::{self, paired::NewClient},
    pairing::{Credential, Refusal},
    security::Policy,
    shooters_api::ApiError,
    AppState,
};
use axum::{
    body::Bytes,
    extract::{ConnectInfo, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4},
    sync::Arc,
    time::Duration,
};

/// The largest `complete` body. The route is public.
const MAX_BODY: usize = 4096;
/// The longest `client_id` and `client_name`, in characters.
const MAX_NAME: usize = 64;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum PairRole {
    Coach,
    Viewer,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartRequest {
    role: PairRole,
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

/// The host of the QR payload: the first LAN IPv4 address, else the first
/// LAN host name, else the `Host` of the request (it passed the guard).
fn qr_host(policy: &Policy, headers: &HeaderMap) -> String {
    let lan = policy.lan_hosts();
    lan.iter()
        .find(|host| host.parse::<SocketAddrV4>().is_ok())
        .or_else(|| lan.iter().next())
        .cloned()
        .or_else(|| {
            headers
                .get(header::HOST)
                .and_then(|host| host.to_str().ok())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "127.0.0.1".to_owned())
}

/// An SVG image of `text` (ADR-013).
fn qr_svg(text: &str) -> Result<String, ApiError> {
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
    body: Bytes,
) -> Result<Response, ApiError> {
    // The route layer already checked the role; check it again (fail closed).
    if role.map(|Extension(role)| role) != Some(Role::Owner) {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "not_allowed",
            "only the owner starts a pairing",
        ));
    }
    let request: StartRequest = serde_json::from_slice(&body)
        .map_err(|_| invalid("role", "role must be coach or viewer"))?;
    let role = match request.role {
        PairRole::Coach => Role::Coach,
        PairRole::Viewer => Role::Viewer,
    };
    let ttl_s = state.app_settings.current().network.pairing_ttl_s.max(1);
    let started = state
        .pairing
        .start(role, Duration::from_secs(u64::from(ttl_s)))
        .map_err(ApiError::internal)?;
    let host = match policy {
        Some(Extension(policy)) => qr_host(&policy, &headers),
        None => qr_host(&Policy::new(0, &[]), &headers),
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
    let id = &request.client_id;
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
    let name = request.client_name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME || name.chars().any(char::is_control) {
        return Err(invalid(
            "client_name",
            "client_name must have 1 to 64 characters",
        ));
    }
    Ok((request, credential))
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
    // Without a peer address all such requests share one limit.
    let ip = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |peer| peer.0.ip());
    if state.pairing.attempt(ip) == Err(Refusal::RateLimited) {
        tracing::info!(%ip, "pairing attempt refused: rate limit");
        return Err(rate_limited());
    }
    let body = axum::body::to_bytes(request.into_body(), MAX_BODY)
        .await
        .map_err(|_| invalid("body", "body too large"))?;
    let (request, credential) = parse_complete(&body)?;
    let store = crate::shooters_api::store(&state)?;
    let granted = state
        .pairing
        .redeem(&credential)
        .map_err(|refusal| match refusal {
            Refusal::RateLimited => rate_limited(),
            Refusal::NoPairing => {
                ApiError::new(StatusCode::NOT_FOUND, "not_found", "no open pairing")
            }
            Refusal::Wrong { remaining } => {
                tracing::info!(%ip, remaining, "pairing attempt refused: wrong credential");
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
    let client_name = request.client_name.trim().to_owned();
    store
        .writer()
        .paired_client(NewClient {
            client_id: request.client_id.clone(),
            client_name: client_name.clone(),
            role: granted.role.name(),
            token_hash: granted.token_hash,
            utc: history::utc_from_unix_ms(u128::try_from(granted.unix_ms).unwrap_or(0)),
        })
        .await
        .map_err(|error| {
            tracing::warn!(%error, "paired client not stored");
            ApiError::internal("the paired client was not stored")
        })?;
    tracing::info!(
        client_id = %request.client_id,
        client_name = %client_name,
        role = granted.role.name(),
        %ip,
        "client paired"
    );
    let cookie = HeaderValue::from_str(&format!(
        "oosst_token={}; HttpOnly; SameSite=Strict; Path=/api/v1",
        granted.client_token
    ))
    .map_err(|_| ApiError::internal("cookie not made"))?;
    let mut response = secret(json!({
        "client_token": granted.client_token,
        "role": granted.role,
        "client_id": request.client_id,
    }));
    response.headers_mut().insert(header::SET_COOKIE, cookie);
    Ok(response)
}
