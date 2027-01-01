//! Roles and the permission table (FR-NET-003, docs/17 §2, ADR-012).
//!
//! The socket peer address decides the role. A loopback peer is `owner`.
//! The outer Origin/Host guard (`crate::security`) has already accepted
//! the request, so the owner rule of docs/14 §9 holds. The station never
//! reads a header such as `X-Forwarded-For` for this decision. A
//! non-loopback peer gets the role of its client token (`Authorization:
//! Bearer`, or the token cookie for `GET`), else no role. A token
//! gives `owner` only on a `--headless` station after the owner claim
//! (FR-NET-003, Q-PI-4).
//!
//! One static table gives the allowed roles of each command (docs/17
//! §3.7) and of each REST route. A command or a route without a table
//! entry is refused for each role except `owner` (fail closed). The UI
//! only hides controls; this module is the enforcement.

pub use crate::paired_clients::Paired;
use crate::{shooters_api::ApiError, AppState};
use axum::{
    extract::{ConnectInfo, MatchedPath, Request, State},
    http::{header, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::net::SocketAddr;

/// The role of a connection (docs/17 §2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Owner,
    Coach,
    Viewer,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Coach => "coach",
            Self::Viewer => "viewer",
        }
    }
}

/// Who can use a command or a route (docs/17 §2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// No role is necessary: UI files, `GET /api/v1/info`, pairing.
    Public,
    /// Each role.
    Read,
    /// `owner` and `coach`.
    Coach,
    /// `owner` only.
    Owner,
}

impl Class {
    pub fn allows(self, role: Option<Role>) -> bool {
        matches!(
            (self, role),
            (Self::Public, _)
                | (_, Some(Role::Owner))
                | (Self::Read, Some(_))
                | (Self::Coach, Some(Role::Coach))
        )
    }
}

use Class::{Coach as C, Owner as O, Public as P, Read as R};

/// The command rows of docs/17 §3.7. A name that ends with `.*` covers
/// each name with that prefix.
pub const COMMANDS: &[(&str, Class)] = &[
    ("session.new", C),
    ("session.start", C),
    ("session.cancel", C),
    ("session.pause", C),
    ("session.resume", C),
    ("session.preview", C),
    ("session.end", C),
    ("session.discard", O),
    ("session.discard.undo", O),
    ("session.sighter", C),
    ("session.phase.next", C),
    ("session.update", C),
    ("shot.undo", C),
    ("shot.delete", C),
    ("shot.restore", C),
    ("shot.exclude", C),
    ("shot.include", C),
    ("shot.promote", C),
    ("shot.place", C),
    ("shot.set_kind", C),
    ("calib.nudge", C),
    ("calib.set_zero", C),
    ("calib.last_shot", C),
    ("calib.mpi_zero", C),
    ("calib.set_av_offset", C),
    ("calib.wizard.start", O),
    ("calib.wizard.step", O),
    ("calib.wizard.cancel", O),
    ("camera.set_control", C),
    ("camera.set_mode", O),
    ("detector.set", C),
    ("audio.set", C),
    ("annotation.add", C),
    ("annotation.edit", C),
    ("annotation.delete", C),
    ("timer.skip", C),
    ("timer.extend", C),
    ("target.confirm", C),
    ("sim.*", O),
];

/// The REST routes: method, route pattern (as the router has it), class.
/// `HEAD` uses the `GET` row.
pub const ROUTES: &[(&str, &str, Class)] = &[
    ("GET", "/", P),
    ("GET", "/{*path}", P),
    ("GET", "/api/v1/info", P),
    // About and the licence texts are public (AGPL §13, FR-SET-010).
    ("GET", "/api/v1/about", P),
    ("GET", "/api/v1/about/license", P),
    ("GET", "/api/v1/about/third-party", P),
    ("GET", "/api/v1/ws", R),
    ("GET", "/api/v1/devices/audio", R),
    ("GET", "/api/v1/audio", R),
    ("POST", "/api/v1/audio/start", C),
    ("POST", "/api/v1/audio/stop", C),
    ("PUT", "/api/v1/audio/threshold", C),
    ("POST", "/api/v1/audio/peak/reset", C),
    ("PUT", "/api/v1/audio/preset", C),
    // The what-if changes nothing, but its result is for the tuning of the gates.
    ("POST", "/api/v1/audio/what-if", C),
    ("GET", "/api/v1/audio/envelope", R),
    ("GET", "/api/v1/audio/snippets/{id}", R),
    ("POST", "/api/v1/audio/fingerprint/teach", O),
    ("POST", "/api/v1/audio/fingerprint/teach/finish", O),
    ("DELETE", "/api/v1/audio/fingerprint/teach", O),
    ("DELETE", "/api/v1/audio/fingerprint/{fire_kind}", O),
    ("GET", "/api/v1/diagnostics", R),
    ("GET", "/api/v1/readiness", R),
    // The bundle has the settings and the client names (FR-DATA-008).
    ("GET", "/api/v1/diagnostics/bundle", O),
    // The recording has images of the room (FR-DATA-011).
    ("GET", "/api/v1/diagnostics/camera-images", O),
    ("POST", "/api/v1/diagnostics/camera-images", O),
    ("DELETE", "/api/v1/diagnostics/camera-images", O),
    ("GET", "/api/v1/diagnostics/camera-images/file", O),
    ("GET", "/api/v1/settings", R),
    ("GET", "/api/v1/settings/schema", R),
    ("GET", "/api/v1/settings/app", R),
    // A coach patch must not have the keys `network` and `station`.
    ("PATCH", "/api/v1/settings/app", C),
    ("GET", "/api/v1/settings/export", R),
    ("POST", "/api/v1/settings/import", C),
    ("PUT", "/api/v1/settings/camera", O),
    ("GET", "/api/v1/settings/trace", R),
    ("PUT", "/api/v1/settings/trace", C),
    ("GET", "/api/v1/devices/sources", R),
    ("GET", "/api/v1/devices/sensors", R),
    ("PUT", "/api/v1/devices/sensors/{id}", O),
    ("DELETE", "/api/v1/devices/sensors/{id}", O),
    ("GET", "/api/v1/devices/cameras", R),
    ("GET", "/api/v1/devices/cameras/{id}/modes", R),
    ("PUT", "/api/v1/devices/cameras/{id}/mode", O),
    ("GET", "/api/v1/devices/cameras/{id}/preview", R),
    ("GET", "/api/v1/devices/cameras/{id}/performance", R),
    ("GET", "/api/v1/devices/cameras/{id}/radius", R),
    // These two reads can open the camera or apply its controls.
    ("GET", "/api/v1/devices/cameras/{id}/detection", C),
    ("GET", "/api/v1/devices/cameras/{id}/controls", C),
    ("POST", "/api/v1/devices/cameras/{id}/calibration/scale", C),
    ("PUT", "/api/v1/devices/cameras/{id}/calibration/zero", C),
    (
        "PUT",
        "/api/v1/devices/cameras/{id}/controls/{control_id}",
        C,
    ),
    ("GET", "/api/v1/targets", R),
    ("GET", "/api/v1/targets/{id}", R),
    ("POST", "/api/v1/targets", C),
    ("POST", "/api/v1/targets/import", C),
    ("PATCH", "/api/v1/targets/{id}", C),
    ("DELETE", "/api/v1/targets/{id}", C),
    ("GET", "/api/v1/targets/{id}/export", R),
    ("GET", "/api/v1/session", R),
    // `session.new`; the handler also checks the command row.
    ("POST", "/api/v1/session", C),
    ("GET", "/api/v1/disciplines", R),
    ("GET", "/api/v1/comparisons", R),
    ("PUT", "/api/v1/comparisons", C),
    ("DELETE", "/api/v1/comparisons", C),
    ("GET", "/api/v1/presets", R),
    ("POST", "/api/v1/presets", C),
    ("POST", "/api/v1/presets/import", C),
    ("GET", "/api/v1/presets/{id}", R),
    ("PATCH", "/api/v1/presets/{id}", C),
    ("DELETE", "/api/v1/presets/{id}", C),
    ("GET", "/api/v1/presets/{id}/export", R),
    ("GET", "/api/v1/history/sessions", R),
    ("GET", "/api/v1/history/sessions/{id}", R),
    ("DELETE", "/api/v1/history/sessions/{id}", O),
    ("POST", "/api/v1/history/sessions/{id}/restore", O),
    ("GET", "/api/v1/history/sessions/{id}/metrics", R),
    ("GET", "/api/v1/history/sessions/{id}/shots/{number}", R),
    ("GET", "/api/v1/history/sessions/{id}/traces", R),
    ("GET", "/api/v1/history/sessions/{id}/export.oosst", R),
    ("POST", "/api/v1/history/import", O),
    ("GET", "/api/v1/data", O),
    ("POST", "/api/v1/data/backup", O),
    ("DELETE", "/api/v1/data/backups/{name}", O),
    ("POST", "/api/v1/data/restore", O),
    ("POST", "/api/v1/data/delete-sessions", O),
    ("GET", "/api/v1/history/progress", R),
    ("GET", "/api/v1/history/results", R),
    ("GET", "/api/v1/history/sessions/{id}/episodes/{number}", R),
    ("GET", "/api/v1/sessions", R),
    ("GET", "/api/v1/sessions/{id}", R),
    // `session.update` of a stored session (FR-SES-008).
    ("PATCH", "/api/v1/sessions/{id}", C),
    // The annotations of a session (FR-COACH-005).
    ("GET", "/api/v1/sessions/{id}/annotations", R),
    ("POST", "/api/v1/sessions/{id}/annotations", C),
    (
        "PATCH",
        "/api/v1/sessions/{id}/annotations/{annotation_id}",
        C,
    ),
    (
        "DELETE",
        "/api/v1/sessions/{id}/annotations/{annotation_id}",
        C,
    ),
    ("GET", "/api/v1/sessions/{id}/shots", R),
    ("GET", "/api/v1/sessions/{id}/series", R),
    ("GET", "/api/v1/sessions/{id}/phases", R),
    ("GET", "/api/v1/sessions/{id}/episodes", R),
    ("GET", "/api/v1/sessions/{id}/sound-events", R),
    ("GET", "/api/v1/sessions/{id}/audit", R),
    ("GET", "/api/v1/live/aim", R),
    ("GET", "/api/v1/sessions/{id}/aim", R),
    ("GET", "/api/v1/sessions/{id}/stats", R),
    ("GET", "/api/v1/sessions/{id}/streams", R),
    ("GET", "/api/v1/sessions/{id}/streams/{stream_id}/chunks", R),
    ("GET", "/api/v1/sessions/{id}/attachments/{aid}", R),
    ("POST", "/api/v1/sessions/{id}/recompute", O),
    ("POST", "/api/v1/sessions/{id}/correct-shot", C),
    ("POST", "/api/v1/sessions/{id}/exclude-shot", C),
    ("POST", "/api/v1/sessions/{id}/shot-delay", O),
    // The stored form of `shot.set_kind` (FR-SES-011).
    ("POST", "/api/v1/sessions/{id}/set-kind", C),
    ("POST", "/api/v1/sessions/{id}/recalibrate", C),
    ("GET", "/api/v1/shooters", R),
    ("POST", "/api/v1/shooters", C),
    ("GET", "/api/v1/shooters/{id}", R),
    ("PATCH", "/api/v1/shooters/{id}", C),
    ("DELETE", "/api/v1/shooters/{id}", C),
    ("GET", "/api/v1/equipment", R),
    ("POST", "/api/v1/equipment", C),
    ("PUT", "/api/v1/equipment/current", C),
    ("GET", "/api/v1/equipment/{id}", R),
    ("PATCH", "/api/v1/equipment/{id}", C),
    ("DELETE", "/api/v1/equipment/{id}", C),
    ("GET", "/api/v1/calibration-profiles", R),
    ("GET", "/api/v1/calibration-profiles/current", R),
    ("PATCH", "/api/v1/calibration-profiles/current", C),
    ("GET", "/api/v1/calibration-profiles/{id}", R),
    ("PATCH", "/api/v1/calibration-profiles/{id}", C),
    ("GET", "/api/v1/calibration-profiles/{id}/versions", R),
    ("GET", "/api/v1/calibration/wizard", R),
    ("POST", "/api/v1/calibration/wizard", O),
    ("DELETE", "/api/v1/calibration/wizard", O),
    ("POST", "/api/v1/calibration/wizard/accept", O),
    ("POST", "/api/v1/calibration/wizard/retry", O),
    ("POST", "/api/v1/calibration/wizard/skip", O),
    // Each command also needs its command row.
    ("POST", "/api/v1/session/action", C),
    ("POST", "/api/v1/session/camera-shot", C),
    ("POST", "/api/v1/session/correct-shot", C),
    ("POST", "/api/v1/session/zero", C),
    ("GET", "/api/v1/simulator", R),
    ("GET", "/api/v1/simulator/truth", R),
    ("POST", "/api/v1/simulator/events", O),
    // Pairing (docs/17 §4.8). A remote client without a token completes it.
    ("POST", "/api/v1/pairing/start", O),
    ("DELETE", "/api/v1/pairing", O),
    ("POST", "/api/v1/pairing/complete", P),
    ("GET", "/api/v1/pairing/clients", O),
    ("DELETE", "/api/v1/pairing/clients/{client_id}", O),
    ("GET", "/api/v1/pairing/claim", P),
    ("GET", "/api/v1/pairing/me", P),
    ("POST", "/api/v1/pairing/claim", P),
    // The LAN state, URLs and QR code (docs/17 §4.8, FR-NET-004).
    ("GET", "/api/v1/network", O),
    // The station list of the hub (docs/17 §4.9, FR-HUB-002).
    ("GET", "/api/v1/hub/stations", R),
    ("POST", "/api/v1/hub/stations", O),
    ("DELETE", "/api/v1/hub/stations/{station_id}", O),
    ("POST", "/api/v1/hub/stations/{station_id}/pair", O),
    ("GET", "/api/v1/hub/stations/{station_id}/ws", R),
    (
        "GET",
        "/api/v1/hub/stations/{station_id}/targets/{target_id}",
        R,
    ),
    ("GET", "/api/v1/hub/stations/{station_id}/session", R),
    ("POST", "/api/v1/hub/range/command", C),
];

/// Settings groups that only the owner can change (docs/17 §2): the
/// network, the station and the data management. `OWNER_SETTINGS` of
/// `web/src/access.ts` has the same groups.
const OWNER_SETTINGS: [&str; 3] = ["network", "station", "storage"];

pub fn command_class(name: &str) -> Option<Class> {
    COMMANDS.iter().find_map(|(row, class)| {
        let hit = match row.strip_suffix('*') {
            Some(prefix) => name.starts_with(prefix),
            None => *row == name,
        };
        hit.then_some(*class)
    })
}

/// True when `role` can run the command `name`. A name without a row
/// is for the owner only.
pub fn command_allowed(role: Role, name: &str) -> bool {
    command_class(name).map_or(role == Role::Owner, |class| class.allows(Some(role)))
}

/// The sorted command names of `welcome.data.permissions` (docs/17 §3.2).
pub fn permissions(role: Role) -> Vec<&'static str> {
    let mut names: Vec<_> = COMMANDS
        .iter()
        .filter(|(_, class)| class.allows(Some(role)))
        .map(|(name, _)| *name)
        .collect();
    names.sort_unstable();
    names
}

pub fn route_class(method: &Method, path: &str) -> Option<Class> {
    let method = if *method == Method::HEAD {
        "GET"
    } else {
        method.as_str()
    };
    ROUTES
        .iter()
        .find(|(m, p, _)| *m == method && *p == path)
        .map(|(_, _, class)| *class)
}

/// True when `role` can apply the settings merge patch.
pub fn settings_patch_allowed(role: Role, patch: &Value) -> bool {
    role == Role::Owner
        || !patch.as_object().is_some_and(|groups| {
            groups.keys().any(|key| {
                OWNER_SETTINGS
                    .iter()
                    .any(|group| key == group || key.starts_with(&format!("{group}.")))
            })
        })
}

/// The 403 `not_allowed` answer (docs/17 §2).
pub fn not_allowed(role: Role, what: &str) -> Response {
    error(
        StatusCode::FORBIDDEN,
        "not_allowed",
        &format!("the role {} cannot use {what}", role.name()),
    )
}

fn error(status: StatusCode, code: &str, message: &str) -> Response {
    (
        status,
        Json(json!({"error": {"code": code, "message": message, "details": null}})),
    )
        .into_response()
}

/// Gives a test connection a role. It exists only in the test build, so
/// no network client can reach it.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub struct TestRole(pub Role);

/// The role from the socket peer address (docs/17 §2).
fn peer_role(request: &Request) -> Option<Role> {
    #[cfg(test)]
    if let Some(TestRole(role)) = request.extensions().get::<TestRole>() {
        return Some(*role);
    }
    let ConnectInfo(peer) = request.extensions().get::<ConnectInfo<SocketAddr>>()?;
    peer.ip()
        .to_canonical()
        .is_loopback()
        .then_some(Role::Owner)
}

/// The client token of a request (docs/17 §2): the `Authorization:
/// Bearer` header, else the token cookie of a `GET` or `HEAD` request. A
/// request with an `Authorization` header never uses the cookie, so a
/// wrong header is refused (fail closed).
fn token(request: &Request) -> Option<&str> {
    let headers = request.headers();
    if headers.contains_key(header::AUTHORIZATION) {
        return bearer(headers);
    }
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        return None;
    }
    cookie(headers, &token_cookie(request)).or_else(|| cookie(headers, TOKEN_COOKIE))
}

/// The value of the cookie `name`.
fn cookie<'a>(headers: &'a axum::http::HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find_map(|(key, value)| (key == name).then_some(value))
}

/// The token of the `Authorization: Bearer` header, else `None`.
pub fn bearer(headers: &axum::http::HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?;
    let (scheme, token) = value.to_str().ok()?.trim().split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
}

/// The cookie of a client that paired before 2026-12-29.
const TOKEN_COOKIE: &str = "oosst_token";

/// The name of the token cookie (FR-NET-015), for example
/// `oosst_token_8080`. A browser sends a cookie to each port of a host.
/// With one name for all ports, a pairing with the range hub replaced the
/// cookie of the station on the same computer.
pub fn token_cookie(request: &Request) -> String {
    request
        .extensions()
        .get::<std::sync::Arc<crate::security::Policy>>()
        .map_or_else(
            || TOKEN_COOKIE.to_owned(),
            |policy| format!("{TOKEN_COOKIE}_{}", policy.port()),
        )
}

/// Stores `last_seen_utc` through the history writer. The request does
/// not wait for it.
pub fn record_seen(state: &AppState, client: &Paired) {
    let (Some(history), Some(utc)) = (state.history.clone(), client.write_seen.clone()) else {
        return;
    };
    let client_id = client.client_id.clone();
    tokio::spawn(async move {
        if let Err(error) = history.writer().paired_seen(client_id, utc).await {
            tracing::warn!(%error, "last_seen_utc of a paired client not stored");
        }
    });
}

/// Route layer: puts the [`Role`] in the request extensions and refuses
/// a request that its role cannot make. A loopback peer is `owner` and
/// its token is not read. Another peer gets the role of its client
/// token, and the request also gets the [`Paired`] client. A request
/// without a role gets 401 `unauthorized`; a role that is not allowed
/// gets 403 `not_allowed`.
pub async fn check(State(state): State<AppState>, mut request: Request, next: Next) -> Response {
    let mut role = peer_role(&request);
    let mut paired = None;
    if role.is_none() {
        paired = token(&request)
            .and_then(|token| state.pairing.clients().authenticate(token))
            // A token gives `owner` only on a `--headless` station, after
            // the owner claim (FR-NET-003, Q-PI-4).
            .filter(|client| client.role != Role::Owner || state.pairing.clients().owner_allowed());
        if let Some(client) = &paired {
            role = Some(client.role);
            record_seen(&state, client);
        }
    }
    let stats = &state.stats;
    let path = request
        .extensions()
        .get::<MatchedPath>()
        .map(|path| path.as_str().to_owned());
    let class = path
        .as_deref()
        .and_then(|path| route_class(request.method(), path));
    // A route without a row is for the owner only (fail closed).
    let allowed = class.map_or(role == Some(Role::Owner), |class| class.allows(role));
    if !allowed {
        stats.role_refused();
        tracing::warn!(
            role = role.map(Role::name),
            method = %request.method(),
            path = request.uri().path(),
            "request refused by the permission table"
        );
        let what = format!("{} {}", request.method(), path.as_deref().unwrap_or("?"));
        return match role {
            Some(role) => not_allowed(role, &what),
            None => ApiError::new(
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "pair this device with the station first",
            )
            .with_details(state.pairing.clients().refusal(token(&request)))
            .into_response(),
        };
    }
    if let Some(role) = role {
        request.extensions_mut().insert(role);
    }
    if let Some(client) = paired {
        request.extensions_mut().insert(client);
    }
    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    fn roles(class: Class) -> BTreeSet<&'static str> {
        [Role::Owner, Role::Coach, Role::Viewer]
            .into_iter()
            .filter(|role| class.allows(Some(*role)))
            .map(Role::name)
            .collect()
    }

    /// The command rows of the docs/17 §3.7 table: each backticked name
    /// of the first column, with the roles of the last column. A name
    /// that starts with `.` replaces the last part of the first name.
    fn docs_commands() -> BTreeMap<String, BTreeSet<&'static str>> {
        let docs = include_str!("../../../docs/design/17-api-and-protocol.md");
        let start = docs.find("### 3.7 Commands").expect("§3.7");
        let section = &docs[start..start + docs[start..].find("\n### ").expect("next section")];
        let mut rows = BTreeMap::new();
        for line in section.lines().filter(|line| line.starts_with("| `")) {
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            let allowed: BTreeSet<&str> = ["owner", "coach", "viewer"]
                .into_iter()
                .filter(|role| cells[cells.len() - 1].contains(role))
                .collect();
            let names: Vec<&str> = cells[0].split('`').skip(1).step_by(2).collect();
            let first = names[0];
            for name in names {
                let full = match name.strip_prefix('.') {
                    Some(tail) => {
                        let stem = first.rsplit_once('.').expect("dotted name").0;
                        format!("{stem}.{tail}")
                    }
                    None => name.to_owned(),
                };
                rows.insert(full, allowed.clone());
            }
        }
        rows
    }

    #[test]
    fn fr_net_003_permission_table_matches_docs_17() {
        let docs = docs_commands();
        let table: BTreeMap<String, BTreeSet<&str>> = COMMANDS
            .iter()
            .map(|(name, class)| ((*name).to_owned(), roles(*class)))
            .collect();
        assert_eq!(table.len(), COMMANDS.len(), "duplicate command rows");
        assert_eq!(table, docs, "docs/17 §3.7 and access::COMMANDS differ");
        // Each command needs at least the owner, and a viewer runs none.
        for (name, class) in COMMANDS {
            assert!(class.allows(Some(Role::Owner)), "{name}");
            assert!(!class.allows(Some(Role::Viewer)), "{name}");
            assert_ne!(*class, Class::Public, "{name}");
        }
        let routes: BTreeSet<_> = ROUTES.iter().map(|(m, p, _)| (*m, *p)).collect();
        assert_eq!(routes.len(), ROUTES.len(), "duplicate route rows");
        // Unknown names and routes are for the owner only (fail closed).
        assert!(command_allowed(Role::Owner, "session.teleport"));
        assert!(!command_allowed(Role::Coach, "session.teleport"));
        assert!(!command_allowed(Role::Viewer, "session.teleport"));
        assert!(command_allowed(Role::Owner, "sim.shot"));
        assert!(!command_allowed(Role::Coach, "sim.shot"));
        assert!(!command_allowed(Role::Coach, "simx"));
        assert_eq!(route_class(&Method::POST, "/api/v1/unknown"), None);
        assert_eq!(
            route_class(&Method::HEAD, "/api/v1/session"),
            Some(Class::Read)
        );
        assert_eq!(permissions(Role::Viewer), Vec::<&str>::new());
    }

    /// FR-SHOT-005: the teach routes are for the owner, as the former
    /// command `audio.fingerprint.train` was. The command is removed.
    #[test]
    fn fr_shot_005_teach_routes_are_for_the_owner() {
        for (method, path) in [
            (Method::POST, "/api/v1/audio/fingerprint/teach"),
            (Method::POST, "/api/v1/audio/fingerprint/teach/finish"),
            (Method::DELETE, "/api/v1/audio/fingerprint/teach"),
            // The router gives the matched path of the route.
            (Method::DELETE, "/api/v1/audio/fingerprint/{fire_kind}"),
        ] {
            assert_eq!(
                route_class(&method, path),
                Some(Class::Owner),
                "{method} {path}"
            );
        }
        assert_eq!(
            route_class(&Method::POST, "/api/v1/audio/fingerprint"),
            None
        );
        assert_eq!(command_class("audio.fingerprint.train"), None);
    }

    /// The classes that docs/17 §4.8 gives the pairing routes: each
    /// backticked `METHOD /path` of a line with `(owner)` or `(public)`.
    #[test]
    fn fr_net_003_fr_net_008_pairing_routes_match_docs_17() {
        let docs = include_str!("../../../docs/design/17-api-and-protocol.md");
        let start = docs.find("### 4.8 Pairing").expect("§4.8");
        let section = &docs[start..start + docs[start..].find("\n## ").expect("next section")];
        let mut checked = BTreeSet::new();
        for line in section.lines().filter(|line| line.starts_with("- `")) {
            let class = if line.contains("(owner)") {
                Class::Owner
            } else if line.contains("(public)") {
                Class::Public
            } else {
                continue;
            };
            for name in line.split('`').skip(1).step_by(2) {
                let Some((method, path)) = name.split_once(' ') else {
                    continue;
                };
                if !["GET", "POST", "PUT", "PATCH", "DELETE"].contains(&method) {
                    continue;
                }
                let path = path.split('?').next().unwrap_or(path);
                // A route of a later task has no row yet: it is owner-only.
                if let Some(row) = ROUTES.iter().find(|(m, p, _)| *m == method && *p == path) {
                    assert_eq!(row.2, class, "{method} {path}");
                    checked.insert(format!("{method} {path}"));
                }
            }
        }
        for route in [
            "POST /api/v1/pairing/start",
            "DELETE /api/v1/pairing",
            "POST /api/v1/pairing/complete",
            "GET /api/v1/pairing/clients",
            "DELETE /api/v1/pairing/clients/{client_id}",
            "GET /api/v1/pairing/claim",
            "POST /api/v1/pairing/claim",
        ] {
            assert!(checked.contains(route), "{route} not in docs/17 §4.8");
        }
        assert!(Class::Public.allows(None));
        assert!(!Class::Owner.allows(Some(Role::Coach)));
    }

    #[test]
    fn fr_net_003_only_a_loopback_peer_is_owner() {
        let request = |peer: &str, forwarded: Option<&str>| {
            let mut builder = Request::builder().uri("/api/v1/session");
            if let Some(forwarded) = forwarded {
                builder = builder.header("x-forwarded-for", forwarded);
            }
            let mut request = builder.body(axum::body::Body::empty()).expect("request");
            let peer: SocketAddr = peer.parse().expect("address");
            request.extensions_mut().insert(ConnectInfo(peer));
            request
        };
        assert_eq!(
            peer_role(&request("127.0.0.1:5000", None)),
            Some(Role::Owner)
        );
        assert_eq!(peer_role(&request("[::1]:5000", None)), Some(Role::Owner));
        assert_eq!(
            peer_role(&request("[::ffff:127.0.0.1]:5000", None)),
            Some(Role::Owner)
        );
        assert_eq!(peer_role(&request("192.168.1.20:5000", None)), None);
        // A header from the client never makes it the owner.
        assert_eq!(
            peer_role(&request("192.168.1.20:5000", Some("127.0.0.1"))),
            None
        );
        let mut no_peer = request("127.0.0.1:5000", None);
        no_peer.extensions_mut().remove::<ConnectInfo<SocketAddr>>();
        assert_eq!(peer_role(&no_peer), None);
    }

    #[test]
    fn fr_net_003_settings_patch_keys() {
        let network = json!({"network": {"lan_enabled": true}});
        assert!(settings_patch_allowed(Role::Owner, &network));
        assert!(!settings_patch_allowed(Role::Coach, &network));
        assert!(!settings_patch_allowed(
            Role::Coach,
            &json!({"station.port": 1})
        ));
        // `storage.backups_keep` 0 deletes the automatic backups.
        let storage = json!({"storage": {"backups_keep": 0}});
        assert!(settings_patch_allowed(Role::Owner, &storage));
        assert!(!settings_patch_allowed(Role::Coach, &storage));
        assert!(settings_patch_allowed(Role::Coach, &json!({"metrics": {}})));
        assert!(settings_patch_allowed(
            Role::Coach,
            &json!({"stationary": {}})
        ));
    }
}
