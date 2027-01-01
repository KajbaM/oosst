//! Settings → Data REST handlers (FR-SET-009; docs/16 §8, docs/17 §4.10).
//!
//! - `GET /api/v1/data`: `{library_path, size_bytes, sessions, backups}`.
//! - `POST /api/v1/data/backup`: a manual backup.
//! - `DELETE /api/v1/data/backups/{name}`: deletes one backup.
//! - `POST /api/v1/data/restore` `{name}`: restores a backup after a safety
//!   backup; 409 while a session is open.
//! - `POST /api/v1/data/delete-sessions` `{confirm: "DELETE"}`: deletes
//!   every stored session after a safety backup; 409 while a session is open.

use crate::history::{backups, HistoryStore};
use crate::session_actor::{Command, LibraryJob, SESSION_OPEN};
use crate::shooters_api::{blocking, store, ApiError};
use crate::AppState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;

fn writer_error(message: String) -> ApiError {
    if message.starts_with(backups::NOT_FOUND) {
        ApiError::new(StatusCode::NOT_FOUND, "not_found", message)
    } else if message.starts_with(backups::DAMAGED) {
        ApiError::new(StatusCode::CONFLICT, "damaged_backup", message)
    } else if message == SESSION_OPEN {
        ApiError::new(StatusCode::CONFLICT, "conflict", message)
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
            SESSION_OPEN,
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
        blocking(move || history.session_count()).await?
    };
    let size: u64 = ["", "-wal"]
        .iter()
        .filter_map(|suffix| std::fs::metadata(format!("{}{suffix}", path.display())).ok())
        .map(|meta| meta.len())
        .sum();
    Ok(Json(json!({
        "library_path": path.display().to_string(),
        "size_bytes": size,
        // With the pages of deleted sessions (NFR-REL-014).
        "free_bytes": history.room_bytes().map(|(free, reusable)| free.saturating_add(reusable)),
        "sessions": count,
        "backups": backups::list(&path),
        "keep_automatic": state.app_settings.current().storage.backups_keep,
    })))
}

/// `POST /api/v1/data/backup`.
pub async fn backup(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let history = store(&state)?;
    let keep = state.app_settings.current().storage.backups_keep as usize;
    blocking(move || history.backup("manual", keep))
        .await
        .map(Json)
}

/// `DELETE /api/v1/data/backups/{name}`. It works during a session too,
/// because the owner can need the space on the disk (NFR-REL-014).
pub async fn delete_backup(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let library = store(&state)?.path().to_path_buf();
    tokio::task::spawn_blocking(move || backups::delete(&library, &name))
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?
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
    if let Err(error) = crate::equipment_api::reload(&state).await {
        tracing::warn!(%error, "equipment profile of the restored library not applied");
    }
    if let Err(error) = crate::sensors::reload(&state).await {
        tracing::warn!(%error, "sensors of the restored library not applied");
    }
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

/// The time between two checks for the daily backup.
const DAILY_CHECK: Duration = Duration::from_secs(60);

/// The time before the next try after a failed daily backup.
const DAILY_RETRY: Duration = Duration::from_secs(3600);

/// Writes the daily automatic backup (docs/16 §8): at start, then on each
/// new UTC day. During a session it waits for the end of the session, so
/// the copy of the library does not use the disk of the session. A failed
/// backup is logged, counts as a History error and is tried again after
/// one hour (A10).
pub async fn run_daily(state: AppState) {
    let mut interval = tokio::time::interval(DAILY_CHECK);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // `None` until a backup fails: the first check runs at the start.
    let mut next_try: Option<tokio::time::Instant> = None;
    // The day of the last backup. The user can delete this backup, and then
    // no other backup of the same day comes.
    let mut done = String::new();
    loop {
        interval.tick().await;
        let Some(history) = state.history.clone() else {
            return;
        };
        let keep = state.app_settings.current().storage.backups_keep as usize;
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis())
            .unwrap_or_default();
        let today = crate::history::utc_from_unix_ms(ms)[..10].to_owned();
        if backups::has_automatic_on(history.path(), &today) {
            done.clone_from(&today);
        }
        if next_try.is_some_and(|at| tokio::time::Instant::now() < at)
            || done == today
            || refuse_open_session(&state).await.is_err()
        {
            continue;
        }
        match blocking(move || history.daily_backup(keep)).await {
            Ok(Some(entry)) => tracing::info!(name = %entry["name"], "daily backup written"),
            Ok(None) => {}
            Err(error) => {
                tracing::error!(?error, "daily backup failed");
                next_try = Some(tokio::time::Instant::now() + DAILY_RETRY);
            }
        }
    }
}
