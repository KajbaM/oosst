//! Target REST handlers (docs/17 §4.3; FR-SCO-001, FR-SCO-008). The
//! built-in targets come from the bundle and are read-only. Custom targets
//! are rows of `target_definition` (docs/16 §4.2) and are in the target
//! registry, so sessions resolve them like built-ins. Each write passes the
//! core parser and validator first (A2). Errors use the docs/17 §4 body.
//!
//! - `GET /api/v1/targets`: `[{id, name, source, version}]`, built-ins
//!   first, then custom targets by name.
//! - `GET /api/v1/targets/{id}`: one target document.
//! - `POST /api/v1/targets` `{target document}`: a new custom target (201).
//! - `PATCH /api/v1/targets/{id}` `{fields}`: a JSON merge patch (RFC 7386).
//! - `DELETE /api/v1/targets/{id}`: deletes a custom target (204).
//! - `GET /api/v1/targets/{id}/export`: the document as a file.
//! - `POST /api/v1/targets/import` `{target document}`: like `POST`.

use crate::shooters_api::{blocking, store, ApiError};
use crate::{target_registry, AppState};
use axum::{
    extract::{Path, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use oosst_core::settings::merge_patch;
use serde_json::{json, Value};

/// Serialises the changes of the custom targets. PATCH reads the document,
/// merges the fields and stores the result, so two changes must not overlap.
static CHANGE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The bundled targets with their list names, in list order.
const BUILTIN: [(&str, &str); 5] = [
    ("issf_10m_air_pistol", "10 m Air Pistol"),
    ("issf_10m_air_rifle", "10 m Air Rifle"),
    ("issf_25m_precision_pistol", "25 m Precision Pistol"),
    ("issf_25m_rapid_fire_pistol", "25 m Rapid Fire Pistol"),
    ("issf_50m_rifle", "50 m Rifle"),
];

fn is_builtin(id: &str) -> bool {
    BUILTIN.iter().any(|(builtin, _)| *builtin == id)
}

fn not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "not_found", "Target not found")
}

fn read_only() -> ApiError {
    ApiError::new(
        StatusCode::CONFLICT,
        "conflict",
        "Built-in targets are read-only. Copy the target to change it",
    )
}

fn invalid(message: impl Into<String>) -> ApiError {
    let message = message.into();
    let mut refused = ApiError::new(StatusCode::BAD_REQUEST, "invalid_args", message.clone());
    refused.details = json!({ "problems": [message] });
    refused
}

/// Gives the document the id `id` and validates it with the core. Returns
/// the name and the stored text.
fn checked(mut document: Value, id: &str) -> Result<(String, String), ApiError> {
    if let Some(object) = document.as_object_mut() {
        object.insert("id".to_owned(), Value::String(id.to_owned()));
    } else {
        return Err(invalid("A target document must be a JSON object"));
    }
    let text = document.to_string();
    let target =
        oosst_core::Target::from_client(document).map_err(|error| invalid(error.to_string()))?;
    Ok((target.name, text))
}

/// 409 when the created, running or paused session uses the target in one
/// of its phases: the scoring of an open session must not change.
async fn refuse_in_use(state: &AppState, id: &str) -> Result<(), ApiError> {
    let snapshot = crate::session_api::snapshot(state)
        .await
        .map_err(|(status, message)| ApiError::new(status, "unavailable", message))?;
    let used = snapshot.target_id == id || snapshot.plan_targets.iter().any(|used| used == id);
    if used && ["created", "running", "paused"].contains(&snapshot.status.as_str()) {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "conflict",
            "The open session uses this target. End the session first",
        ));
    }
    Ok(())
}

/// Loads the stored custom targets into the registry (at start).
pub fn load_registry(history: &crate::history::HistoryStore) -> Result<usize, String> {
    let rows = history.custom_targets()?;
    let count = rows.len();
    target_registry::load(
        rows.into_iter()
            .filter_map(|row| Some((row["id"].as_str()?.to_owned(), row["target"].to_string()))),
    );
    Ok(count)
}

/// The document of a built-in or a custom target.
fn document(id: &str) -> Option<Value> {
    crate::target_data(id).and_then(|text| serde_json::from_str(&text).ok())
}

pub async fn list(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let mut items: Vec<Value> = BUILTIN
        .iter()
        .map(|(id, name)| json!({"id": id, "name": name, "source": "builtin", "version": 1}))
        .collect();
    if let Some(history) = state.history.clone() {
        for row in blocking(move || history.custom_targets()).await? {
            items.push(json!({
                "id": row["id"], "name": row["name"], "source": "custom", "version": row["version"],
            }));
        }
    }
    Ok(Json(Value::Array(items)))
}

pub async fn get(Path(id): Path<String>) -> Result<Json<Value>, ApiError> {
    document(&id).map(Json).ok_or_else(not_found)
}

async fn insert(state: &AppState, document: Value) -> Result<(StatusCode, Json<Value>), ApiError> {
    let id = format!("custom_{}", uuid::Uuid::now_v7().simple());
    let (name, text) = checked(document, &id)?;
    let row = store(state)?
        .writer()
        .target_create(id.clone(), name, text.clone())
        .await
        .map_err(ApiError::internal)?;
    target_registry::set(&id, &text);
    Ok((StatusCode::CREATED, Json(row)))
}

/// `POST /api/v1/targets`: 201 with the new row.
pub async fn create(
    State(state): State<AppState>,
    Json(document): Json<Value>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    insert(&state, document).await
}

/// `POST /api/v1/targets/import`: 201 with the new row.
pub async fn import(
    State(state): State<AppState>,
    Json(document): Json<Value>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    insert(&state, document).await
}

/// `PATCH /api/v1/targets/{id}`: merges the fields into the stored
/// document. The id does not change; the version grows by 1.
pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(patch): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    if is_builtin(&id) {
        return Err(read_only());
    }
    let _change = CHANGE.lock().await;
    let mut document = target_registry::get(&id)
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .ok_or_else(not_found)?;
    refuse_in_use(&state, &id).await?;
    merge_patch(&mut document, &patch);
    let (name, text) = checked(document, &id)?;
    let row = store(&state)?
        .writer()
        .target_update(id.clone(), name, text.clone())
        .await
        .map_err(ApiError::internal)?;
    if row.is_null() {
        return Err(not_found());
    }
    target_registry::set(&id, &text);
    Ok(Json(row))
}

/// `DELETE /api/v1/targets/{id}`: 204. Saved sessions keep their copy.
pub async fn delete(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    if is_builtin(&id) {
        return Err(read_only());
    }
    let _change = CHANGE.lock().await;
    refuse_in_use(&state, &id).await?;
    if store(&state)?
        .writer()
        .target_delete(id.clone())
        .await
        .map_err(ApiError::internal)?
    {
        target_registry::remove(&id);
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(not_found())
    }
}

/// `GET /api/v1/targets/{id}/export`: the document as `<id>.json`.
pub async fn export(Path(id): Path<String>) -> Result<Response, ApiError> {
    let document = document(&id).ok_or_else(not_found)?;
    // Target ids match `^[a-z0-9_]+$`, so the file name needs no escape.
    let disposition = format!("attachment; filename=\"{id}.json\"");
    Ok(([(header::CONTENT_DISPOSITION, disposition)], Json(document)).into_response())
}
