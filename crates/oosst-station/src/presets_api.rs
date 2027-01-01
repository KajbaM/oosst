//! Session preset REST handlers (docs/17 §4.3; FR-MOD-002, FR-MOD-005).
//! The built-in presets come from the bundle and are read-only. Custom and
//! imported presets are in the library table `mode_preset` (docs/16 §4.2).
//! Each write passes the core parser and validator first (A2). Errors use
//! the docs/17 §4 body `{"error":{"code","message","details"}}`.
//!
//! - `GET /api/v1/presets`: built-in presets, then custom presets by name.
//! - `GET /api/v1/presets/{id}`: one preset document.
//! - `POST /api/v1/presets` `{preset document}`: a new custom preset (201).
//! - `PATCH /api/v1/presets/{id}` `{fields}`: a JSON merge patch (RFC 7386)
//!   of a custom preset.
//! - `DELETE /api/v1/presets/{id}`: deletes a custom preset (204).
//! - `GET /api/v1/presets/{id}/export`: the document as a file.
//! - `POST /api/v1/presets/import` `{preset document}`: a new imported
//!   preset (201).

use crate::history::mode_presets::NewPreset;
use crate::shooters_api::{blocking, store, ApiError};
use crate::{presets, AppState};
use axum::{
    extract::{Path, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use oosst_core::session::{Preset, PresetError};
use serde_json::{json, Value};

/// Serialises the changes of the custom presets. PATCH reads the document,
/// merges the fields and stores the result, so two changes must not overlap.
static CHANGE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "not_found", "Preset not found")
}

fn read_only() -> ApiError {
    ApiError::new(
        StatusCode::CONFLICT,
        "conflict",
        "Built-in presets are read-only. Copy the preset to change it",
    )
}

/// 400 `invalid_args` with the core problem text. `details.problems` has
/// one text for each problem.
fn invalid(error: &PresetError) -> ApiError {
    let problems: Vec<String> = match error {
        PresetError::Parse(message) => vec![message.clone()],
        PresetError::Invalid(problems) => problems.iter().map(ToString::to_string).collect(),
    };
    let mut refused = ApiError::new(StatusCode::BAD_REQUEST, "invalid_args", error.to_string());
    refused.details = json!({ "problems": problems });
    refused
}

/// The stored row of a custom preset, or `None`. Without a library there
/// are no custom presets.
async fn stored(state: &AppState, id: &str) -> Result<Option<Value>, ApiError> {
    let Some(history) = state.history.clone() else {
        return Ok(None);
    };
    let id = id.to_owned();
    blocking(move || history.mode_preset(&id)).await
}

/// The custom preset `id` for `session.new`, parsed and validated again
/// by the core (FR-MOD-005).
pub(crate) async fn custom(state: &AppState, id: &str) -> Result<Preset, String> {
    let row = stored(state, id)
        .await
        .map_err(|_| format!("Could not read preset {id}"))?
        .ok_or_else(|| format!("Unknown preset {id}"))?;
    Preset::from_json(&row["preset"].to_string())
        .map_err(|error| format!("Invalid preset {id}: {error}"))
}

/// The document of a built-in or a custom preset.
async fn document(state: &AppState, id: &str) -> Result<Value, ApiError> {
    if let Some(document) = presets::document(id) {
        return Ok(document);
    }
    stored(state, id)
        .await?
        .map(|row| row["preset"].clone())
        .ok_or_else(not_found)
}

pub async fn list(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let mut items = match presets::list() {
        Value::Array(items) => items,
        _ => Vec::new(),
    };
    if let Some(history) = state.history.clone() {
        for row in blocking(move || history.mode_presets()).await? {
            // The table holds only validated documents (A10: count none
            // as dropped). A row that the core refuses is not listed.
            match serde_json::from_value::<Preset>(row["preset"].clone()) {
                Ok(preset) => items.push(presets::summary(
                    &preset,
                    row["source"].as_str().unwrap_or_default(),
                )),
                Err(error) => tracing::warn!(id = %row["id"], %error, "stored preset not listed"),
            }
        }
    }
    Ok(Json(Value::Array(items)))
}

pub async fn get(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    document(&state, &id).await.map(Json)
}

/// Stores a validated document with a new custom id.
async fn insert(
    state: &AppState,
    document: Value,
    source: &'static str,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let id = presets::custom_id();
    let (preset, json) = presets::checked(document, &id).map_err(|error| invalid(&error))?;
    let store = store(state)?;
    let row = store
        .writer()
        .preset_create(NewPreset {
            id,
            name: preset.name,
            source,
            json,
        })
        .await
        .map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, Json(row)))
}

/// `POST /api/v1/presets`: 201 with the new row.
pub async fn create(
    State(state): State<AppState>,
    Json(document): Json<Value>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    insert(&state, document, "custom").await
}

/// `POST /api/v1/presets/import`: 201 with the new row.
pub async fn import(
    State(state): State<AppState>,
    Json(document): Json<Value>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    insert(&state, document, "imported").await
}

/// Applies a JSON merge patch (RFC 7386): an object merges key by key,
/// `null` removes the key, and each other value replaces the target.
fn merge(target: &mut Value, patch: &Value) {
    let Value::Object(fields) = patch else {
        *target = patch.clone();
        return;
    };
    if !target.is_object() {
        *target = json!({});
    }
    if let Value::Object(object) = target {
        for (key, value) in fields {
            if value.is_null() {
                object.remove(key);
            } else {
                merge(object.entry(key.clone()).or_insert(Value::Null), value);
            }
        }
    }
}

/// `PATCH /api/v1/presets/{id}`: merges the fields into the stored
/// document. The id does not change.
pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(patch): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    if presets::is_built_in(&id) {
        return Err(read_only());
    }
    let store = store(&state)?;
    let _change = CHANGE.lock().await;
    let mut document = stored(&state, &id).await?.ok_or_else(not_found)?["preset"].clone();
    merge(&mut document, &patch);
    let (preset, json) = presets::checked(document, &id).map_err(|error| invalid(&error))?;
    let row = store
        .writer()
        .preset_update(id, preset.name, json)
        .await
        .map_err(ApiError::internal)?;
    if row.is_null() {
        return Err(not_found());
    }
    Ok(Json(row))
}

/// `DELETE /api/v1/presets/{id}`: 204. Stored sessions keep their copy.
pub async fn delete(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    if presets::is_built_in(&id) {
        return Err(read_only());
    }
    let store = store(&state)?;
    if store
        .writer()
        .preset_delete(id)
        .await
        .map_err(ApiError::internal)?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(not_found())
    }
}

/// `GET /api/v1/presets/{id}/export`: the document as `<id>.json`.
pub async fn export(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let document = document(&state, &id).await?;
    // Preset ids match `^[a-z0-9_]+$`, so the file name needs no escape.
    let disposition = format!("attachment; filename=\"{id}.json\"");
    Ok(([(header::CONTENT_DISPOSITION, disposition)], Json(document)).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_mod_005_patch_is_a_json_merge_patch() {
        let mut target =
            json!({"name": "A", "notes": "x", "phases": [1, 2], "o": {"a": 1, "b": 2}});
        merge(
            &mut target,
            &json!({"name": "B", "notes": null, "phases": [3], "o": {"b": null, "c": 3}}),
        );
        assert_eq!(
            target,
            json!({"name": "B", "phases": [3], "o": {"a": 1, "c": 3}})
        );
    }
}
