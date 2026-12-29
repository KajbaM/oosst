//! About and the diagnostics bundle (FR-SET-010, FR-DATA-008, ADR-008).
//!
//! - `GET /api/v1/about`: versions, the licence and the source of this
//!   version (AGPL-3.0-or-later §13: a user of the network service can get
//!   the source).
//! - `GET /api/v1/about/license`: the licence text, built into the binary.
//! - `GET /api/v1/about/third-party`: `THIRD_PARTY_LICENSES.txt` of the
//!   installation, when the package has it.
//! - `GET /api/v1/diagnostics/bundle`: one JSON file with the diagnostics,
//!   the about data, the settings and the last lines of the log, as a
//!   download.

use crate::AppState;
use axum::{
    extract::State,
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};
use std::path::PathBuf;

/// The licence of OOSST (`Cargo.toml`, `LICENSE`).
pub const LICENSE_ID: &str = env!("CARGO_PKG_LICENSE");
const LICENSE_TEXT: &str = include_str!("../../../LICENSE");

/// The source repository of this version, from `Cargo.toml`; `None` when
/// the build does not name one (`docs/21` A-REL-1).
pub fn repository() -> Option<&'static str> {
    Some(env!("CARGO_PKG_REPOSITORY")).filter(|url| !url.is_empty())
}

/// The places of `THIRD_PARTY_LICENSES.txt`: next to the binary (archive),
/// the Debian documentation folder, and the repository root (development).
fn third_party_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(folder) = exe.parent() {
            out.push(folder.join("THIRD_PARTY_LICENSES.txt"));
            out.push(folder.join("../share/doc/oosst/THIRD_PARTY_LICENSES.txt"));
        }
    }
    out.push(PathBuf::from(
        "/usr/share/doc/oosst/THIRD_PARTY_LICENSES.txt",
    ));
    out.push(PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../THIRD_PARTY_LICENSES.txt"
    )));
    out
}

fn third_party_text() -> Option<String> {
    third_party_paths()
        .into_iter()
        .find_map(|path| std::fs::read_to_string(path).ok())
}

/// The about document.
pub fn about_json() -> Value {
    json!({
        "name": "OOSST",
        "version": env!("CARGO_PKG_VERSION"),
        "core_version": oosst_core::VERSION,
        "library_schema": crate::history::LATEST_VERSION,
        "build_profile": if cfg!(debug_assertions) { "debug" } else { "release" },
        "license": LICENSE_ID,
        "repository": repository(),
        "third_party_available": third_party_text().is_some(),
    })
}

/// `GET /api/v1/about`.
pub async fn about() -> Json<Value> {
    Json(about_json())
}

fn text(body: String) -> Response {
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], body).into_response()
}

/// `GET /api/v1/about/license`.
pub async fn license() -> Response {
    text(LICENSE_TEXT.to_owned())
}

/// `GET /api/v1/about/third-party`.
pub async fn third_party() -> Response {
    match third_party_text() {
        Some(body) => text(body),
        None => (
            StatusCode::NOT_FOUND,
            "THIRD_PARTY_LICENSES.txt is not installed; `cargo xtask licenses` writes it",
        )
            .into_response(),
    }
}

/// `GET /api/v1/diagnostics/bundle` (FR-DATA-008): owner only, because it
/// has the settings, the client names and the log.
pub async fn bundle(State(state): State<AppState>) -> Response {
    let body = serde_json::to_vec_pretty(&bundle_document(&state).await).unwrap_or_default();
    (
        [
            (header::CONTENT_TYPE, "application/json".to_owned()),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"oosst-diagnostics.json\"".to_owned(),
            ),
        ],
        body,
    )
        .into_response()
}

/// The document of the diagnostics bundle (FR-DATA-008, FR-DATA-011).
pub async fn bundle_document(state: &AppState) -> Value {
    let actor = crate::diagnostics::actor_snapshot(&state.commands).await;
    let log = tokio::task::spawn_blocking(crate::log_file::last_lines)
        .await
        .unwrap_or_default();
    json!({
        "schema": "oosst.diagnostics_bundle.v1",
        "about": about_json(),
        "diagnostics": crate::diagnostics::build(state, actor),
        "settings": {
            "app": serde_json::to_value(&*state.app_settings.current()).unwrap_or(Value::Null),
            "camera": serde_json::to_value(state.camera_settings.snapshot()).unwrap_or(Value::Null),
        },
        "log": log,
    })
}
