//! REST handlers of the camera images for a problem report (FR-DATA-011,
//! docs/17 §4). All are owner routes: the images show the room.
//!
//! - `GET /api/v1/diagnostics/camera-images`: `{state, duration_s, …}`.
//! - `POST /api/v1/diagnostics/camera-images`: starts a recording, 202; 409
//!   `conflict` without a running camera or during a recording.
//! - `DELETE /api/v1/diagnostics/camera-images`: deletes the recording.
//! - `GET /api/v1/diagnostics/camera-images/file`: the `tar` file.

use crate::recording::images::{self, Refused};
use crate::shooters_api::{blocking, ApiError};
use crate::AppState;
use axum::{
    body::Body,
    extract::State,
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};
use std::io::Read;

/// The bytes of one part of the download.
const PART: usize = 256 * 1024;

fn document(state: &AppState) -> Value {
    let mut doc =
        serde_json::to_value(state.camera_settings.images.status()).unwrap_or(Value::Null);
    doc["duration_s"] = json!(images::DURATION.as_secs());
    doc
}

fn refused(refused: Refused) -> ApiError {
    let message = match refused {
        Refused::NoCamera => "The camera is not running. Start a session or the camera preview.",
        Refused::Busy => "A recording of camera images runs.",
    };
    ApiError::new(StatusCode::CONFLICT, "conflict", message)
}

pub async fn status(State(state): State<AppState>) -> Json<Value> {
    Json(document(&state))
}

pub async fn start(State(state): State<AppState>) -> Result<Response, ApiError> {
    images::start(&state).map_err(refused)?;
    Ok((StatusCode::ACCEPTED, Json(document(&state))).into_response())
}

pub async fn delete(State(state): State<AppState>) -> Result<StatusCode, ApiError> {
    let result = blocking(move || Ok(images::delete(&state))).await?;
    result
        .map_err(refused)?
        .map_err(|error| ApiError::internal(error.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

/// Sends the file in parts: it can be larger than the free memory of a
/// small computer.
pub async fn file(State(state): State<AppState>) -> Result<Response, ApiError> {
    let missing = || {
        ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "There is no recording of camera images.",
        )
    };
    let path = images::file(&state).ok_or_else(missing)?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let opened = blocking(move || {
        Ok(std::fs::File::open(&path).and_then(|file| Ok((file.metadata()?.len(), file))))
    })
    .await?;
    let (size, mut file) = opened.map_err(|_| missing())?;
    let stream = async_stream::stream! {
        loop {
            let read = tokio::task::spawn_blocking(move || {
                let mut part = vec![0; PART];
                let result = file.read(&mut part).map(|count| {
                    part.truncate(count);
                    part
                });
                (file, result)
            })
            .await;
            match read {
                Ok((next, Ok(part))) if !part.is_empty() => {
                    file = next;
                    yield Ok(bytes::Bytes::from(part));
                }
                Ok((_, Ok(_))) => break,
                Ok((_, Err(error))) => {
                    yield Err(error);
                    break;
                }
                Err(error) => {
                    yield Err(std::io::Error::other(error));
                    break;
                }
            }
        }
    };
    Ok((
        [
            (header::CONTENT_TYPE, "application/x-tar".to_owned()),
            (header::CONTENT_LENGTH, size.to_string()),
            (header::CACHE_CONTROL, "no-store".to_owned()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
        ],
        Body::from_stream(stream),
    )
        .into_response())
}
