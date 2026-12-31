//! `.oosst` session file REST handlers (FR-DATA-004, FR-DATA-005,
//! FR-REP-007; docs/16 §7, docs/17 §4.4).
//!
//! - `GET /api/v1/history/sessions/{id}/export.oosst`: the session file.
//! - `POST /api/v1/history/import[?on_conflict=replace|copy]` with the file
//!   as the body: 200 `{status: imported|replaced|copied|identical, id}`,
//!   409 `conflict` with `details {id, stored, file}`, 400 for a refused
//!   file or another `on_conflict` value. `copied` gives the new session id
//!   (Q-DATA-12). 409 `invalid_state` for a replace of the session that
//!   runs in Live. The session actor runs the import when it holds the
//!   session, and reloads it after the import (A5).

use crate::access::Role;
use crate::history::archive;
use crate::shooters_api::{blocking, store, ApiError};
use crate::AppState;
use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde::Deserialize;
use serde_json::Value;
use std::path::PathBuf;

/// A folder of its own for one job; the migration of a file writes a
/// `backups` folder next to it.
fn job_folder(kind: &str) -> Result<PathBuf, ApiError> {
    let folder = std::env::temp_dir().join(format!("oosst-{kind}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).map_err(|error| ApiError::internal(error.to_string()))?;
    Ok(folder)
}

/// The file name of a session title: characters outside `A–Z a–z 0–9 - _`
/// become `_`.
fn file_name(title: &str) -> String {
    let name: String = title
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if name.is_empty() {
        "session".to_owned()
    } else {
        name
    }
}

#[derive(Deserialize, Default)]
pub struct ExportQuery {
    /// Physiological streams go into the file only on request (NFR-SEC-006).
    #[serde(default)]
    include_physiology: bool,
}

/// `GET /api/v1/history/sessions/{id}/export.oosst[?include_physiology=true]`
/// (FR-DATA-004, NFR-SEC-006).
pub async fn export(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<ExportQuery>,
    role: Option<Extension<Role>>,
) -> Result<Response, ApiError> {
    let owner = role.is_some_and(|Extension(role)| role == Role::Owner);
    if query.include_physiology && !owner {
        // FR-SEN-040, until the consent rules of NFR-SEC-007 exist.
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "not_allowed",
            "Only the owner can export physiological data",
        ));
    }
    let history = store(&state)?;
    let job = move || -> Result<(Vec<u8>, String), String> {
        let title = history
            .session(&id)?
            .and_then(|detail| detail["snapshot"]["title"].as_str().map(str::to_owned))
            .ok_or_else(|| "Session not found".to_owned())?;
        let bytes = archive::export(history.path(), &id, query.include_physiology)?;
        Ok((bytes, title))
    };
    let result = tokio::task::spawn_blocking(job)
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;
    let (bytes, title) = result.map_err(|message| {
        if message == "Session not found" {
            ApiError::new(StatusCode::NOT_FOUND, "not_found", message)
        } else {
            ApiError::internal(message)
        }
    })?;
    let disposition = format!("attachment; filename=\"{}.oosst\"", file_name(&title));
    Ok((
        [
            (header::CONTENT_TYPE, "application/vnd.sqlite3".to_owned()),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        bytes,
    )
        .into_response())
}

#[derive(Deserialize, Default)]
pub struct ImportQuery {
    #[serde(default)]
    on_conflict: Option<String>,
}

/// `POST /api/v1/history/import` (FR-DATA-005).
pub async fn import(
    State(state): State<AppState>,
    Query(query): Query<ImportQuery>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let on_conflict = match query.on_conflict.as_deref() {
        None => archive::OnConflict::Ask,
        Some("replace") => archive::OnConflict::Replace,
        Some("copy") => archive::OnConflict::Copy,
        Some(other) => {
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                "invalid_args",
                format!("on_conflict must be replace or copy, not {other}"),
            ))
        }
    };
    let answer = import_bytes(&state, body.clone(), None, on_conflict).await;
    // The rows of a deleted session stay until the end of the undo time. The
    // user does not see that session, so there is no conflict to decide.
    let deleted = matches!(&answer, Err(error) if error.details["deleted"] == true);
    if deleted {
        return import_bytes(&state, body, None, archive::OnConflict::Replace)
            .await
            .map(Json);
    }
    answer.map(Json)
}

/// Imports the `.oosst` file `body` into the library (FR-DATA-005). The
/// hub collects the finished sessions of its stations with it (FR-HUB-007).
/// With `expected`, a file of another session is refused: it could replace a
/// session that the caller did not ask for.
pub(crate) async fn import_bytes(
    state: &AppState,
    body: Bytes,
    expected: Option<&str>,
    on_conflict: archive::OnConflict,
) -> Result<Value, ApiError> {
    let history = store(state)?;
    let folder = job_folder("import")?;
    let path = folder.join("session.oosst");
    let checked = {
        let path = path.clone();
        tokio::task::spawn_blocking(move || {
            std::fs::write(&path, &body).map_err(|error| error.to_string())?;
            archive::check_file(&path)
        })
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?
    };
    let checked = checked.and_then(|id| archive::expect_session(id, expected));
    let result = match checked {
        // Through the session actor: it may hold this session (A5).
        Ok(id) => {
            let job = crate::session_actor::StoredJob::Import { path, on_conflict };
            crate::sessions_api::run_stored_job(state, &history, id, job).await
        }
        Err(message) => Err(message),
    };
    let _ = std::fs::remove_dir_all(&folder);
    let answer = result.map_err(|message| {
        if message == archive::ACTIVE {
            ApiError::new(StatusCode::CONFLICT, "invalid_state", message)
        } else if message.starts_with(archive::REFUSED) {
            let mut refused =
                ApiError::new(StatusCode::BAD_REQUEST, "invalid_args", message.clone());
            refused.details = serde_json::json!({ "problems": [message] });
            refused
        } else {
            ApiError::internal(message)
        }
    })?;
    if answer["status"] == "conflict" {
        let mut conflict = ApiError::new(
            StatusCode::CONFLICT,
            "conflict",
            "The library has this session with other content",
        );
        conflict.details = answer;
        return Err(conflict);
    }
    // A custom target of the file resolves at once (FR-SCO-008).
    let reload = history.clone();
    blocking(move || crate::targets_api::load_registry(&reload)).await?;
    Ok(answer)
}
