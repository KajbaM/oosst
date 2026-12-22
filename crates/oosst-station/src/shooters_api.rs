//! Shooter profile REST handlers (docs/17 §4.3; FR-PRO-001). Reads use
//! read-only connections; the history writer thread stores the changes.
//! Errors use the docs/17 §4 body `{"error":{"code","message","details"}}`.
//!
//! - `GET /api/v1/shooters?include_archived=` (archived shooters only on request)
//! - `GET /api/v1/shooters/{id}`
//! - `POST /api/v1/shooters` `{name, handedness?, dominant_eye?, birth_year?, notes?, prefs?}`
//! - `PATCH /api/v1/shooters/{id}` (the same fields and `archived`)
//! - `DELETE /api/v1/shooters/{id}` (only a shooter that nothing uses)

use crate::history::{
    profile_delete::{ProfileDelete, ProfileUse},
    shooters::ShooterPatch,
    HistoryStore,
};
use crate::AppState;
use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

/// An error response with the docs/17 §4 body.
#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
    pub(crate) details: Value,
}

impl ApiError {
    /// The error code, for example `conflict`.
    pub(crate) fn code(&self) -> &'static str {
        self.code
    }

    /// The error message.
    pub(crate) fn message(&self) -> &str {
        &self.message
    }

    pub(crate) fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            details: Value::Null,
        }
    }

    pub(crate) fn internal(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", message)
    }

    /// 400 `invalid_args` with the refused field in `details.field`.
    pub(crate) fn invalid(invalid: crate::history::shooters::Invalid) -> Self {
        Self {
            details: json!({"field": invalid.field}),
            ..Self::new(StatusCode::BAD_REQUEST, "invalid_args", invalid.message)
        }
    }

    /// 400 `invalid_args` for a removed request field, with the field in
    /// `details.field` (A10: the station does not ignore it silently).
    pub(crate) fn removed_field(field: &str, message: impl Into<String>) -> Self {
        Self {
            details: json!({ "field": field }),
            ..Self::new(StatusCode::BAD_REQUEST, "invalid_args", message)
        }
    }

    /// The error with `details`.
    pub(crate) fn with_details(self, details: Value) -> Self {
        Self { details, ..self }
    }

    fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", "Shooter not found")
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body =
            json!({"error": {"code": self.code, "message": self.message, "details": self.details}});
        (self.status, Json(body)).into_response()
    }
}

pub(crate) fn store(state: &AppState) -> Result<Arc<HistoryStore>, ApiError> {
    state.history.clone().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "unavailable",
            "History unavailable",
        )
    })
}

pub(crate) async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(job)
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?
        .map_err(ApiError::internal)
}

/// Parses and validates a POST or PATCH body. 400 `invalid_args` names the
/// refused field in `details.field`.
fn parse(body: &Bytes, create: bool) -> Result<ShooterPatch, ApiError> {
    let patch: ShooterPatch = serde_json::from_slice(body).map_err(|error| {
        ApiError::new(StatusCode::BAD_REQUEST, "invalid_args", error.to_string())
    })?;
    patch.validate(create).map_err(ApiError::invalid)
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ListQuery {
    include_archived: bool,
}

pub async fn list(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let store = store(&state)?;
    blocking(move || store.shooters(query.include_archived))
        .await
        .map(Json)
}

pub async fn get(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let store = store(&state)?;
    blocking(move || store.shooter(&id))
        .await?
        .map(Json)
        .ok_or_else(ApiError::not_found)
}

/// `POST /api/v1/shooters`: 201 with the new shooter.
pub async fn create(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let patch = parse(&body, true)?;
    let store = store(&state)?;
    let shooter = store
        .writer()
        .shooter_create(patch)
        .await
        .map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, Json(shooter)))
}

/// `PATCH /api/v1/shooters/{id}`: edit, archive (`archived: true`) or
/// unarchive (`archived: false`).
pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let patch = parse(&body, false)?;
    let store = store(&state)?;
    let shooter = store
        .writer()
        .shooter_update(id, patch)
        .await
        .map_err(ApiError::internal)?;
    if shooter.is_null() {
        return Err(ApiError::not_found());
    }
    Ok(Json(shooter))
}

/// 409 `conflict` for a profile that is in use. `details` has the number
/// of rows that use it.
pub(crate) fn in_use(message: impl Into<String>, used: ProfileUse) -> ApiError {
    ApiError::new(StatusCode::CONFLICT, "conflict", message).with_details(json!(used))
}

/// The created, running or paused session, if any.
pub(crate) async fn open_session(state: &AppState) -> Result<Option<crate::Snapshot>, ApiError> {
    let snapshot = crate::session_api::snapshot(state)
        .await
        .map_err(|(status, message)| ApiError::new(status, "unavailable", message))?;
    Ok(["created", "running", "paused"]
        .contains(&snapshot.status.as_str())
        .then_some(snapshot))
}

/// `DELETE /api/v1/shooters/{id}`: 204. A shooter with a session or an
/// equipment profile stays (409): archive it instead.
pub async fn delete(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let store = store(&state)?;
    if open_session(&state)
        .await?
        .is_some_and(|session| session.shooter_id.as_deref() == Some(id.as_str()))
    {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "conflict",
            "The open session uses this shooter. End the session first",
        ));
    }
    match store
        .writer()
        .shooter_delete(id)
        .await
        .map_err(ApiError::internal)?
    {
        ProfileDelete::Deleted => Ok(StatusCode::NO_CONTENT),
        ProfileDelete::NotFound => Err(ApiError::not_found()),
        ProfileDelete::InUse(used) => Err(in_use(
            "This shooter has sessions or equipment profiles. Archive the shooter instead",
            used,
        )),
        // Only an equipment profile gives this result.
        ProfileDelete::Last => Err(ApiError::internal("Unexpected delete result")),
    }
}
