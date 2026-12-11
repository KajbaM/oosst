//! Settings → Data REST handlers (FR-SET-009; docs/16 §8, docs/17 §4.10).
//!
//! - `GET /api/v1/data`: `{library_path, size_bytes, sessions, backups}`.
//! - `POST /api/v1/data/backup`: a manual backup.
//! - `POST /api/v1/data/restore` `{name}`: restores a backup after a safety
//!   backup; 409 while a session is open.
//! - `POST /api/v1/data/delete-sessions` `{confirm: "DELETE"}`: deletes
//!   every stored session after a safety backup; 409 while a session is open.

use crate::history::{backups, HistoryStore};
use crate::session_actor::{Command, LibraryJob};
use crate::shooters_api::{blocking, store, ApiError};
use crate::AppState;
use axum::{extract::State, http::StatusCode, Json};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

fn writer_error(message: String) -> ApiError {
    if message.starts_with(backups::NOT_FOUND) {
        ApiError::new(StatusCode::NOT_FOUND, "not_found", message)
    } else {
        ApiError::internal(message)
    }
}

/// 409 while a session is created, running or paused.
async fn refuse_open_session(state: &AppState) -> Result<(), ApiError> {
    let snapshot = crate::session_api::snapshot(state)
        .await
        .map_err(|(status, message)| ApiError::new(status, "unavailable", message))?;
    if ["created", "running", "paused"].contains(&snapshot.status.as_str()) {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "conflict",
            "A session is open. End the session first",
        ));
    }
    Ok(())
}

/// `GET /api/v1/data`.
pub async fn get(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let history = store(&state)?;
    let path = history.path().to_path_buf();
    let count = {
        let history = history.clone();
        blocking(move || {
            history
                .sessions()
                .map(|list| list.as_array().map_or(0, Vec::len))
        })
        .await?
    };
    let size: u64 = ["", "-wal"]
        .iter()
        .filter_map(|suffix| std::fs::metadata(format!("{}{suffix}", path.display())).ok())
        .map(|meta| meta.len())
        .sum();
    Ok(Json(json!({
        "library_path": path.display().to_string(),
        "size_bytes": size,
        "sessions": count,
        "backups": backups::list(&path),
        "keep_automatic": state.app_settings.current().storage.backups_keep,
    })))
}

/// `POST /api/v1/data/backup`.
pub async fn backup(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let history = store(&state)?;
    let path = history.path().to_path_buf();
    history
        .writer()
        .backup(
            path,
            "manual",
            state.app_settings.current().storage.backups_keep as usize,
        )
        .await
        .map(Json)
        .map_err(writer_error)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestoreRequest {
    name: String,
}

/// `POST /api/v1/data/restore`.
pub async fn restore(
    State(state): State<AppState>,
    Json(request): Json<RestoreRequest>,
) -> Result<Json<Value>, ApiError> {
    refuse_open_session(&state).await?;
    let history = store(&state)?;
    let path = history.path().to_path_buf();
    let answer = library_job(
        &state,
        &history,
        LibraryJob::Restore {
            library: path,
            name: request.name,
        },
    )
    .await
    .map_err(writer_error)?;
    // Custom targets of the restored library resolve at once (FR-SCO-008).
    let reload = history.clone();
    blocking(move || crate::targets_api::load_registry(&reload)).await?;
    Ok(Json(answer))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteRequest {
    #[serde(default)]
    confirm: String,
}

/// `POST /api/v1/data/delete-sessions`.
pub async fn delete_sessions(
    State(state): State<AppState>,
    Json(request): Json<DeleteRequest>,
) -> Result<Json<Value>, ApiError> {
    if request.confirm != "DELETE" {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_args",
            "Type DELETE to confirm",
        ));
    }
    refuse_open_session(&state).await?;
    let history = store(&state)?;
    let path = history.path().to_path_buf();
    library_job(&state, &history, LibraryJob::DeleteSessions(path))
        .await
        .map(Json)
        .map_err(writer_error)
}

/// Runs a library job on the session actor, so it closes the ended session
/// that it holds (A5). Without a history writer in the actor, the job runs
/// on the writer of `history`.
async fn library_job(
    state: &AppState,
    history: &HistoryStore,
    job: LibraryJob,
) -> Result<Value, String> {
    let (reply, result) = tokio::sync::oneshot::channel();
    let command = Command::LibraryJob {
        job: job.clone(),
        reply,
    };
    let held = match state.commands.send(command).await {
        Ok(()) => result.await.ok().flatten(),
        Err(_) => None,
    };
    match held {
        Some(result) => result,
        None => job.run(history.writer()).await,
    }
}

/// Writes the daily automatic backup (docs/16 §8): one check now, then one
/// each hour. A failed backup is logged and tried again in the next check
/// (A10).
pub fn spawn_daily(
    history: Arc<HistoryStore>,
    settings: Arc<crate::app_settings::AppSettingsStore>,
) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(3600));
        loop {
            interval.tick().await;
            let path = history.path().to_path_buf();
            let ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_millis())
                .unwrap_or_default();
            let today = crate::history::utc_from_unix_ms(ms)[..10].to_owned();
            if backups::has_automatic_on(&path, &today) {
                continue;
            }
            let keep = settings.current().storage.backups_keep as usize;
            match history.writer().backup(path, "auto", keep).await {
                Ok(entry) => tracing::info!(name = %entry["name"], "daily backup written"),
                Err(error) => tracing::error!(%error, "daily backup failed"),
            }
        }
    });
}
