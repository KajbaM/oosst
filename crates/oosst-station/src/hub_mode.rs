//! Hub mode of the station binary (FR-HUB-001, docs/design/14 §7,
//! change `multi-station-hub`).
//!
//! `oosst-station --hub` runs the web server, the library, the settings
//! and the pairing, but it opens no camera and no microphone and owns no
//! shooting session:
//! - [`StationMode::tasks`] gives the background tasks of a mode. The hub
//!   starts none of the capture tasks (input loop, device watcher, perf).
//! - [`refuses_command`] gives the `cmd` names that the hub refuses with
//!   [`CODE`]. [`guard`] refuses the REST routes of the capture devices and
//!   the live session with 409 and [`CODE`]. Each refusal is counted
//!   (`security.rejected_hub_mode`) and logged (A10).
//! - `crate::locations` puts the settings and the library of the hub in
//!   the subfolder [`crate::locations::HUB_FOLDER`].
//!
//! This module is not the stream fan-out `crate::hub`.

use crate::AppState;
use axum::{
    extract::{MatchedPath, Request, State},
    http::{Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use serde_json::json;

/// The rejection code of a command or a route that the hub does not run
/// (docs/17 §3.9).
pub const CODE: &str = "not_supported_in_hub_mode";

/// The mode of the station process: `mode` of `GET /api/v1/info`.
/// Implements FR-HUB-001 (docs/design/14 §7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StationMode {
    /// A shooting station with a camera and a microphone.
    #[default]
    Station,
    /// A range hub without capture devices and without a session.
    Hub,
}

/// A background task that the station starts after the setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    /// The input loop: the camera capture and the shot decisions.
    Inputs,
    /// The camera and microphone watcher.
    DeviceWatch,
    /// The performance sampler of the camera and the session.
    Perf,
    /// The live-fire hole detection (FR-CAL-013).
    HoleWatch,
    /// The computer stays awake during a session (NFR-REL-019).
    KeepAwake,
}

impl StationMode {
    /// The mode for the `--hub` flag.
    pub fn from_flag(hub: bool) -> Self {
        if hub {
            Self::Hub
        } else {
            Self::Station
        }
    }

    /// True when the mode advertises `_oosst._tcp` with mDNS. The hub
    /// does not: it would list itself and the other hubs (FR-HUB-002,
    /// docs/17 §1).
    pub fn advertises(self) -> bool {
        self == Self::Station
    }

    /// True when the mode opens capture devices and sensors (FR-HUB-001).
    pub fn has_devices(self) -> bool {
        self == Self::Station
    }

    /// The background tasks of the mode. The hub starts none: it opens no
    /// camera and no microphone (FR-HUB-001, docs/design/14 §7).
    pub fn tasks(self) -> &'static [Task] {
        match self {
            Self::Station => &[
                Task::Inputs,
                Task::DeviceWatch,
                Task::Perf,
                Task::HoleWatch,
                Task::KeepAwake,
            ],
            Self::Hub => &[],
        }
    }
}

/// The command names and prefixes (`.` at the end) that need the session
/// actor or a capture device. The hub refuses them (FR-HUB-001).
const SESSION_COMMANDS: &[&str] = &[
    "session.",
    "shot.",
    "calib.",
    "camera.",
    "detector.set",
    "audio.set",
    "annotation.",
    "timer.",
    "target.confirm",
    "sim.",
];

/// True when `mode` refuses the `cmd` `name` with [`CODE`]
/// (FR-HUB-001, docs/design/14 §7).
pub fn refuses_command(mode: StationMode, name: &str) -> bool {
    mode == StationMode::Hub
        && SESSION_COMMANDS.iter().any(|entry| {
            if entry.ends_with('.') {
                name.starts_with(entry)
            } else {
                name == *entry
            }
        })
}

/// The route prefixes that the hub refuses for each method: the capture
/// devices. A device list opens the devices to read their modes.
const DEVICE_ROUTES: &[&str] = &["/api/v1/devices"];

/// The route prefixes that the hub refuses for each method except `GET`:
/// the live session, the microphone, the camera selection, the
/// calibration wizard and the simulator.
const SESSION_ROUTES: &[&str] = &[
    "/api/v1/session",
    "/api/v1/audio",
    "/api/v1/settings/camera",
    "/api/v1/calibration/wizard",
    "/api/v1/diagnostics/camera-images",
    "/api/v1/simulator",
];

fn under(path: &str, prefix: &str) -> bool {
    path.strip_prefix(prefix)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// True when `mode` refuses the route `path` (the pattern of the router)
/// for `method` (FR-HUB-001, docs/design/14 §7).
pub fn refuses_route(mode: StationMode, method: &Method, path: &str) -> bool {
    mode == StationMode::Hub
        && (DEVICE_ROUTES.iter().any(|prefix| under(path, prefix))
            || (method != Method::GET
                && method != Method::HEAD
                && SESSION_ROUTES.iter().any(|prefix| under(path, prefix))))
}

/// The error message of a refused command or route.
pub fn message(what: &str) -> String {
    format!(
        "the hub runs no camera, no microphone and no session: {what} is not supported in hub mode"
    )
}

/// Refuses the routes of [`refuses_route`] with 409 and [`CODE`]
/// (FR-HUB-001, docs/17 §4). The permission check runs before it.
pub async fn guard(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let path = request
        .extensions()
        .get::<MatchedPath>()
        .map(|path| path.as_str().to_owned());
    match path {
        Some(path) if refuses_route(state.mode, request.method(), &path) => {
            state.stats.hub_mode_refused();
            let what = format!("{} {path}", request.method());
            tracing::warn!(route = %what, "request refused in hub mode");
            (
                StatusCode::CONFLICT,
                Json(json!({"error": {"code": CODE, "message": message(&what), "details": null}})),
            )
                .into_response()
        }
        _ => next.run(request).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_hub_001_hub_mode_starts_no_capture_task() {
        assert!(StationMode::Hub.tasks().is_empty());
        assert_eq!(
            StationMode::Station.tasks(),
            &[
                Task::Inputs,
                Task::DeviceWatch,
                Task::Perf,
                Task::HoleWatch,
                Task::KeepAwake
            ]
        );
        assert_eq!(StationMode::from_flag(true), StationMode::Hub);
        assert_eq!(StationMode::from_flag(false), StationMode::Station);
        assert_eq!(
            serde_json::to_value(StationMode::Hub).ok(),
            Some(json!("hub"))
        );
        assert_eq!(
            serde_json::to_value(StationMode::Station).ok(),
            Some(json!("station"))
        );
    }

    #[test]
    fn fr_hub_001_hub_refuses_each_command_of_the_permission_table() {
        for (name, _) in crate::access::COMMANDS {
            let name = name.trim_end_matches('*');
            let name = if name.ends_with('.') {
                format!("{name}shot")
            } else {
                name.to_owned()
            };
            assert!(refuses_command(StationMode::Hub, &name), "{name}");
            assert!(!refuses_command(StationMode::Station, &name), "{name}");
        }
        // A name that only starts with a refused name is not a match.
        assert!(!refuses_command(StationMode::Hub, "audio.settings"));
        assert!(!refuses_command(StationMode::Hub, "sessions.list"));
    }

    #[test]
    fn fr_hub_001_hub_refuses_the_device_and_session_routes() {
        let hub = StationMode::Hub;
        for (method, path) in [
            (Method::GET, "/api/v1/devices/cameras"),
            (Method::GET, "/api/v1/devices/cameras/{id}/preview"),
            (
                Method::PUT,
                "/api/v1/devices/cameras/{id}/controls/{control_id}",
            ),
            (Method::GET, "/api/v1/devices/audio"),
            (Method::POST, "/api/v1/session"),
            (Method::POST, "/api/v1/session/action"),
            (Method::POST, "/api/v1/audio/start"),
            (Method::PUT, "/api/v1/settings/camera"),
            (Method::POST, "/api/v1/calibration/wizard"),
            (Method::POST, "/api/v1/simulator/events"),
        ] {
            assert!(refuses_route(hub, &method, path), "{method} {path}");
            assert!(
                !refuses_route(StationMode::Station, &method, path),
                "{method} {path}"
            );
        }
        for (method, path) in [
            (Method::GET, "/api/v1/info"),
            (Method::GET, "/api/v1/session"),
            (Method::GET, "/api/v1/audio"),
            (Method::GET, "/api/v1/sessions"),
            (Method::PATCH, "/api/v1/sessions/{id}"),
            (Method::POST, "/api/v1/history/import"),
            (Method::POST, "/api/v1/pairing/start"),
            (Method::PATCH, "/api/v1/settings/app"),
        ] {
            assert!(!refuses_route(hub, &method, path), "{method} {path}");
        }
    }
}
