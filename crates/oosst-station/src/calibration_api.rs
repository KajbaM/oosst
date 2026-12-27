//! Calibration profile REST handlers (docs/17 §4.3; FR-CAL-015).
//! Reads use read-only connections. Errors use the docs/17 §4 body.
//!
//! - `GET /api/v1/calibration-profiles?equipment_id=&target_id=` returns
//!   `{profiles}`. The two filters are optional.
//! - `GET /api/v1/calibration-profiles/current?equipment_id=&target_id=`
//!   returns `{profile, version}` of the equipment and the target. Without
//!   `equipment_id`, the current equipment profile applies.
//! - `GET /api/v1/calibration-profiles/{id}` returns one profile.
//! - `GET /api/v1/calibration-profiles/{id}/versions` returns `{versions}`,
//!   oldest first.
//! - `PATCH /api/v1/calibration-profiles/current` changes the orientation
//!   and the roll of the current equipment profile and a target. The
//!   change creates a `manual` version (FR-CAL-002, FR-CAL-005).
//! - `PATCH /api/v1/calibration-profiles/{id}` `{restore_version_id}`
//!   makes the values of an earlier version current again.

use crate::history::calibration::VersionReason;
use crate::shooters_api::{blocking, store, ApiError};
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use oosst_core::geometry::CalibrationParams;
use oosst_core::settings::Settings;
use serde::Deserialize;
use serde_json::{json, Map, Value};

fn not_found() -> ApiError {
    ApiError::new(
        StatusCode::NOT_FOUND,
        "not_found",
        "Calibration profile not found",
    )
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ProfileQuery {
    equipment_id: Option<String>,
    target_id: Option<String>,
}

pub async fn list(
    State(state): State<AppState>,
    Query(query): Query<ProfileQuery>,
) -> Result<Json<Value>, ApiError> {
    let store = store(&state)?;
    let mut profiles = blocking(move || store.calibration_profiles()).await?;
    profiles.retain(|profile| {
        [
            ("equipment_id", &query.equipment_id),
            ("target_id", &query.target_id),
        ]
        .iter()
        .all(|(key, wanted)| wanted.as_deref().is_none_or(|id| profile[*key] == id))
    });
    Ok(Json(json!({ "profiles": profiles })))
}

/// The profile and its current version for an equipment and a target.
pub async fn current(
    State(state): State<AppState>,
    Query(query): Query<ProfileQuery>,
) -> Result<Json<Value>, ApiError> {
    let Some(target_id) = query.target_id else {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_args",
            "target_id is required",
        ));
    };
    let store = store(&state)?;
    let selected = query
        .equipment_id
        .or_else(|| state.camera_settings.equipment().map(|(id, _)| id));
    blocking(move || {
        let Some(equipment_id) =
            selected.map_or_else(|| store.default_equipment_id(), |id| Ok(Some(id)))?
        else {
            return Ok(None);
        };
        store.calibration_current(&equipment_id, &target_id)
    })
    .await?
    .map(Json)
    .ok_or_else(not_found)
}

fn invalid(field: &str, message: impl Into<String>) -> ApiError {
    let mut error = ApiError::new(StatusCode::BAD_REQUEST, "invalid_args", message);
    error.details = json!({ "field": field });
    error
}

fn conflict(message: impl Into<String>) -> ApiError {
    ApiError::new(StatusCode::CONFLICT, "conflict", message)
}

/// Checks a `PATCH …/current` body against the settings schema (A3) and
/// returns the target and the fields to change.
fn parse_change(body: Value) -> Result<(String, Map<String, Value>), ApiError> {
    let Value::Object(mut fields) = body else {
        return Err(invalid("body", "The body must be a JSON object"));
    };
    let target_id = match fields.remove("target_id") {
        Some(Value::String(id)) if crate::target_data(&id).is_some() => id,
        _ => return Err(invalid("target_id", "Unknown target id")),
    };
    for (key, value) in &fields {
        let leaves: Vec<(String, &Value)> = match (key.as_str(), value) {
            ("roll_deg", _) => vec![("calibration.roll_deg".to_owned(), value)],
            ("orientation", Value::Object(orientation)) => orientation
                .iter()
                .map(|(name, value)| (format!("orientation.{name}"), value))
                .collect(),
            _ => return Err(invalid(key, format!("`{key}` cannot be changed here"))),
        };
        for (leaf, value) in leaves {
            Settings::validate_leaf(&leaf, value)
                .map_err(|error| invalid(&leaf, error.to_string()))?;
        }
    }
    Ok((target_id, fields))
}

/// A restored version changes the scale and the zero too, so it needs a
/// station without a running session (docs/10 §8). Simulator mode has no
/// versions.
async fn refuse_during_session(state: &AppState, message: &str) -> Result<(), ApiError> {
    let session = crate::session_api::snapshot(state)
        .await
        .map_err(|(_, message)| ApiError::internal(message))?;
    if matches!(session.status.as_str(), "running" | "paused") {
        return Err(conflict(message));
    }
    if state.camera_settings.simulator().is_some() {
        return Err(conflict("Simulator mode has no calibration versions"));
    }
    Ok(())
}

/// `PATCH /api/v1/calibration-profiles/current` `{target_id, orientation?,
/// roll_deg?}`: stores the orientation and the roll as a new `manual`
/// version of the current equipment profile and the target (FR-CAL-002,
/// FR-CAL-005, FR-CAL-015). Returns `{profile, version}`. Values that do
/// not change create no version. During a session the change applies from
/// now, as an accepted wizard step: no sample is recomputed (docs/10 §8).
/// 409 in simulator mode, which has no versions.
pub async fn update_current(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let (target_id, fields) = parse_change(body)?;
    if state.camera_settings.simulator().is_some() {
        return Err(conflict("Simulator mode has no calibration versions"));
    }
    let store = store(&state)?;
    crate::calibration_sync::change(&state, &target_id, VersionReason::Manual, |params| {
        let orientation = &mut params.orientation;
        // A change without `orientation` keeps the orientation.
        let changed = fields.get("orientation").and_then(Value::as_object);
        for (name, value) in changed.into_iter().flatten() {
            match (name.as_str(), value) {
                ("rotate", value) => {
                    orientation.rotate = value.as_u64().map_or(0, |rotate| rotate as u16);
                }
                ("mirror_h", value) => orientation.mirror_h = value == true,
                ("mirror_v", value) => orientation.mirror_v = value == true,
                _ => {}
            }
        }
        if let Some(roll_deg) = fields.get("roll_deg").and_then(Value::as_f64) {
            params.roll_deg = roll_deg;
        }
    })
    .await
    .map_err(ApiError::internal)?;
    let equipment_id = state
        .camera_settings
        .equipment()
        .map(|(id, _)| id)
        .ok_or_else(|| ApiError::internal("No current equipment profile"))?;
    blocking(move || store.calibration_current(&equipment_id, &target_id))
        .await?
        .map(Json)
        .ok_or_else(not_found)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestoreRequest {
    restore_version_id: String,
}

/// `PATCH /api/v1/calibration-profiles/{id}` `{restore_version_id}`: stores
/// the values of an earlier version of the profile as a new `manual`
/// version (FR-CAL-015). Versions are immutable, so the history shows the
/// restore. Returns `{profile, version}`. The profile must belong to the
/// current equipment, because the camera path and the settings file have
/// the values of that equipment only.
pub async fn restore(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<RestoreRequest>,
) -> Result<Json<Value>, ApiError> {
    let store = store(&state)?;
    let reader = std::sync::Arc::clone(&store);
    let profile_id = id.clone();
    let (profile, versions) = blocking(move || {
        Ok((
            reader.calibration_profile(&profile_id)?,
            reader.calibration_versions(&profile_id)?,
        ))
    })
    .await?;
    let profile = profile.ok_or_else(not_found)?;
    let params: CalibrationParams = versions
        .iter()
        .find(|version| version["id"] == request.restore_version_id.as_str())
        .map(|version| serde_json::from_value(version["params"].clone()))
        .ok_or_else(|| {
            invalid(
                "restore_version_id",
                "The calibration profile has no such version",
            )
        })?
        .map_err(|error| ApiError::internal(error.to_string()))?;
    refuse_during_session(
        &state,
        "End the session before you restore a calibration version",
    )
    .await?;
    let current = state.camera_settings.equipment().map(|(id, _)| id);
    if current.is_none() || profile["equipment_id"].as_str() != current.as_deref() {
        return Err(conflict(
            "Select the equipment of this calibration profile first",
        ));
    }
    // The scale, the roll and the A/V offset are values of one camera
    // (docs/10 §8).
    let camera = state.camera_settings.snapshot().selected_device_id;
    if params.camera_id.is_some() && params.camera_id != camera {
        return Err(conflict(
            "This version belongs to another camera. Select that camera first, or calibrate this camera",
        ));
    }
    let target_id = profile["target_id"].as_str().unwrap_or_default().to_owned();
    let (offset_us, reason) = (params.av_offset_us, VersionReason::Manual);
    crate::calibration_sync::change(&state, &target_id, reason, |values| {
        *values = params;
    })
    .await
    .map_err(ApiError::internal)?;
    // The A/V offset belongs to all targets (FR-SHOT-007).
    crate::calibration_sync::share_av_offset(&state, offset_us, reason)
        .await
        .map_err(ApiError::internal)?;
    let equipment_id = current.unwrap_or_default();
    blocking(move || store.calibration_current(&equipment_id, &target_id))
        .await?
        .map(Json)
        .ok_or_else(not_found)
}

pub async fn get(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let store = store(&state)?;
    blocking(move || store.calibration_profile(&id))
        .await?
        .map(Json)
        .ok_or_else(not_found)
}

pub async fn versions(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let store = store(&state)?;
    blocking(move || {
        if store.calibration_profile(&id)?.is_none() {
            return Ok(None);
        }
        store.calibration_versions(&id).map(Some)
    })
    .await?
    .map(|versions| Json(json!({ "versions": versions })))
    .ok_or_else(not_found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::calibration::{NewVersion, VersionReason};
    use crate::{app_settings, audio, camera, diagnostics, history, hub};
    use axum::response::IntoResponse;
    use oosst_core::geometry::CalibrationParams;
    use std::sync::Arc;

    fn state(store: Arc<history::HistoryStore>) -> AppState {
        let (commands, _) = tokio::sync::mpsc::channel(1);
        let stats = Arc::new(diagnostics::StationStats::new());
        AppState {
            sensors: Arc::default(),
            history: Some(store),
            commands,
            events: tokio::sync::broadcast::channel(1).0,
            camera_settings: Arc::new(camera::CameraSettingsStore::with_audio_test_history(
                std::time::Instant::now(),
            )),
            app_settings: Arc::new(app_settings::AppSettingsStore::load_from(
                std::env::temp_dir()
                    .join(format!("oosst-calibration-{}.json", uuid::Uuid::now_v7())),
            )),
            audio: Arc::new(audio::AudioService::new()),
            hub: hub::Hub::new(hub::HubConfig::default(), Arc::clone(&stats)),
            pairing: crate::pairing::Pairing::system(),
            network: crate::network_api::NetworkState::local(),
            mode: crate::hub_mode::StationMode::Station,
            stations: None,
            stats,
        }
    }

    fn status(error: ApiError) -> StatusCode {
        error.into_response().status()
    }

    /// FR-CAL-015, docs/17 §4.3: the read-only calibration endpoints list
    /// the profiles, one profile, its versions and the current version.
    #[tokio::test]
    async fn fr_cal_015_calibration_profile_endpoints_list_profiles_and_versions() {
        let folder = std::env::temp_dir().join(format!("oosst-cal-api-{}", uuid::Uuid::now_v7()));
        let (store, writer) = history::HistoryStore::open(folder.join("oosst.db")).expect("db");
        let equipment = store
            .default_equipment_id()
            .expect("read")
            .expect("default");
        let target = "issf_10m_air_pistol".to_owned();
        let state = state(Arc::clone(&store));
        let Json(empty) = list(State(state.clone()), Query(ProfileQuery::default()))
            .await
            .expect("list");
        assert_eq!(empty, json!({"profiles": []}));

        for zero in [0.0, 1.0] {
            writer
                .calibration_version_create(NewVersion {
                    equipment_id: equipment.clone(),
                    target_id: target.clone(),
                    reason: VersionReason::Manual,
                    params: CalibrationParams {
                        zero_mm: [zero, 0.0],
                        ..CalibrationParams::default()
                    },
                })
                .await
                .expect("version");
        }
        let Json(all) = list(State(state.clone()), Query(ProfileQuery::default()))
            .await
            .expect("list");
        let profiles = all["profiles"].as_array().expect("profiles");
        assert_eq!(profiles.len(), 1);
        let id = profiles[0]["id"].as_str().expect("id").to_owned();
        let other = ProfileQuery {
            target_id: Some("issf_10m_air_rifle".to_owned()),
            ..ProfileQuery::default()
        };
        let Json(none) = list(State(state.clone()), Query(other))
            .await
            .expect("list");
        assert_eq!(none, json!({"profiles": []}));

        let Json(one) = get(State(state.clone()), Path(id.clone()))
            .await
            .expect("get");
        assert_eq!(one, profiles[0]);
        let Json(listed) = versions(State(state.clone()), Path(id.clone()))
            .await
            .expect("versions");
        let listed = listed["versions"].as_array().expect("versions").clone();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[1]["parent_id"], listed[0]["id"]);
        assert_eq!(listed[1]["params"]["zero_mm"], json!([1.0, 0.0]));

        // Without `equipment_id`, the current (here the default) profile applies.
        let query = ProfileQuery {
            target_id: Some(target.clone()),
            ..ProfileQuery::default()
        };
        let Json(current) = current(State(state.clone()), Query(query))
            .await
            .expect("current");
        assert_eq!(current["profile"]["id"], id);
        assert_eq!(current["version"], listed[1]);

        let missing = ProfileQuery {
            equipment_id: Some(equipment),
            target_id: Some("issf_10m_air_rifle".to_owned()),
        };
        let error = super::current(State(state.clone()), Query(missing))
            .await
            .expect_err("no profile");
        assert_eq!(status(error), StatusCode::NOT_FOUND);
        let error = super::current(State(state.clone()), Query(ProfileQuery::default()))
            .await
            .expect_err("no target");
        assert_eq!(status(error), StatusCode::BAD_REQUEST);
        for error in [
            get(State(state.clone()), Path("x".to_owned()))
                .await
                .expect_err("get"),
            versions(State(state.clone()), Path("x".to_owned()))
                .await
                .expect_err("versions"),
        ] {
            assert_eq!(status(error), StatusCode::NOT_FOUND);
        }
        drop((state, store, writer));
        let _ = std::fs::remove_dir_all(folder);
    }
}
