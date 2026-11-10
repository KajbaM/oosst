//! Calibration profile REST handlers, read-only (docs/17 §4.3; FR-CAL-015).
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

use crate::shooters_api::{blocking, store, ApiError};
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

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
