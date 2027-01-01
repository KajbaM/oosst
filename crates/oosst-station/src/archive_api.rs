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
use crate::session_upload::{discard, receive, refused, ImportFolder};
use crate::shooters_api::{blocking, store, ApiError};
use crate::AppState;
use axum::{
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Extension, Json,
};
use futures_util::Stream;
use serde::Deserialize;
use serde_json::Value;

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
    body: Body,
) -> Result<Json<Value>, ApiError> {
    let mut parts = body.into_data_stream();
    let received = receive_import(&state, &query, &mut parts).await;
    if received.is_err() {
        discard(&mut parts, archive::MAX_FILE_BYTES).await;
    }
    let (folder, on_conflict) = received?;
    // The import also ends when the client goes away now (`change_task`).
    import_file(&state, &folder, None, on_conflict)
        .await
        .map(Json)
}

/// Checks the query and writes the session file to a folder of its own.
async fn receive_import<E: std::fmt::Display>(
    state: &AppState,
    query: &ImportQuery,
    parts: &mut (impl Stream<Item = Result<Bytes, E>> + Unpin),
) -> Result<(ImportFolder, archive::OnConflict), ApiError> {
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
    let folder = ImportFolder::new(store(state)?.path())?;
    receive(parts, &folder.file(), archive::MAX_FILE_BYTES).await?;
    Ok((folder, on_conflict))
}

/// Imports the `.oosst` file in `folder` into the library (FR-DATA-005). The
/// hub collects the finished sessions of its stations with it (FR-HUB-007).
/// With `expected`, a file of another session is refused: it could replace a
/// session that the caller did not ask for.
pub(crate) async fn import_file(
    state: &AppState,
    folder: &ImportFolder,
    expected: Option<&str>,
    on_conflict: archive::OnConflict,
) -> Result<Value, ApiError> {
    let history = store(state)?;
    let path = folder.file();
    let checked = {
        let path = path.clone();
        tokio::task::spawn_blocking(move || archive::check_file(&path))
            .await
            .map_err(|error| ApiError::internal(error.to_string()))?
    };
    let id = checked
        .and_then(|id| archive::expect_session(id, expected))
        .map_err(import_error)?;
    // Through the session actor: it may hold this session (A5).
    let import = |on_conflict| {
        let path = path.clone();
        let job = crate::session_actor::StoredJob::Import { path, on_conflict };
        crate::sessions_api::run_stored_job(state, &history, id.clone(), job)
    };
    let mut answer = import(on_conflict).await.map_err(import_error)?;
    // The rows of a deleted session stay until the end of the undo time. The
    // user does not see that session, so there is no conflict to decide.
    if expected.is_none() && answer["status"] == "conflict" && answer["deleted"] == true {
        answer = import(archive::OnConflict::Replace)
            .await
            .map_err(import_error)?;
    }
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

fn import_error(message: String) -> ApiError {
    if message == archive::ACTIVE {
        ApiError::new(StatusCode::CONFLICT, "invalid_state", message)
    } else if message.starts_with(archive::REFUSED) {
        refused(message)
    } else {
        ApiError::internal(message)
    }
}
