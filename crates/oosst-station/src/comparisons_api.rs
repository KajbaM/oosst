//! The imported results for the comparison in the share image (FR-REP-012,
//! docs/17 §4.3). The built-in results are in the core.
//!
//! - `GET /api/v1/comparisons`: `{imported}`, the document or `null`.
//! - `PUT /api/v1/comparisons` `{document}`: replaces the document.
//! - `DELETE /api/v1/comparisons`: removes the document (204).

use crate::shooters_api::{blocking, store, ApiError};
use crate::AppState;
use axum::{extract::State, http::StatusCode, Json};
use oosst_core::comparison::ReferenceResults;
use serde_json::{json, Value};

pub async fn get(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let Some(history) = state.history.clone() else {
        return Ok(Json(json!({ "imported": null })));
    };
    let imported = blocking(move || history.imported_comparisons()).await?;
    Ok(Json(json!({ "imported": imported })))
}

pub async fn put(
    State(state): State<AppState>,
    Json(document): Json<ReferenceResults>,
) -> Result<Json<Value>, ApiError> {
    document
        .check()
        .map_err(|message| ApiError::new(StatusCode::BAD_REQUEST, "invalid_args", message))?;
    let answer = json!({ "imported": document });
    store(&state)?
        .writer()
        .store_comparisons(Some(document))
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(answer))
}

pub async fn delete(State(state): State<AppState>) -> Result<StatusCode, ApiError> {
    store(&state)?
        .writer()
        .store_comparisons(None)
        .await
        .map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}
