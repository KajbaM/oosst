//! The camera routes `/api/v1/devices/cameras…` (docs/17 §4.1).

use crate::{access, calibration_sync, camera, equipment_api, history, target_data, AppState};
use axum::{
    body::Body,
    extract::{ConnectInfo, Extension, Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::{sync::mpsc, time};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CameraControlRequest {
    value: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CameraSelectionRequest {
    device_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScaleLockRequest {
    target_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ZeroCalibrationRequest {
    target_id: String,
    zero_x_mm: f64,
    zero_y_mm: f64,
}

/// Runs a call of the camera driver on a blocking thread (A4, NFR-REL-008).
/// A driver call can take some seconds. On a worker of the async runtime it
/// would stop the live streams of all clients.
pub(crate) async fn camera_call<T: Send + 'static>(
    state: &AppState,
    call: impl FnOnce(&camera::CameraSettingsStore) -> T + Send + 'static,
) -> Result<T, (StatusCode, String)> {
    let settings = Arc::clone(&state.camera_settings);
    tokio::task::spawn_blocking(move || call(&settings))
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))
}

pub(crate) async fn cameras(
    State(state): State<AppState>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let cameras = camera_call(&state, camera::enumerate)
        .await?
        .map_err(|error| (StatusCode::SERVICE_UNAVAILABLE, error))?;
    Ok(Json(
        serde_json::to_value(cameras).unwrap_or(Value::Array(Vec::new())),
    ))
}

pub(crate) async fn select_camera(
    State(state): State<AppState>,
    Json(request): Json<CameraSelectionRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let turn = calibration_sync::turn(&state).await;
    camera_call(&state, move |settings| {
        camera::select_device(settings, &request.device_id)
    })
    .await?
    .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    apply_selected_camera(&state, turn).await?;
    Ok(Json(
        serde_json::to_value(state.camera_settings.snapshot()).unwrap_or(Value::Null),
    ))
}

/// Stores the selected camera in the current equipment profile. Then makes
/// its calibration current, because the scale of a version belongs to the
/// camera that measured it (FR-CAL-015, docs/10 §8).
pub(crate) async fn apply_selected_camera(
    state: &AppState,
    turn: calibration_sync::Turn<'_>,
) -> Result<(), (StatusCode, String)> {
    // The camera path uses the new camera now, also when the save fails.
    let imported = calibration_sync::import_selected(state, turn).await;
    save_equipment_camera(state).await?;
    imported.map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))
}

pub(crate) async fn camera_modes(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, String)> {
    camera_call(&state, move |settings| {
        camera::modes(&id, settings).map(Json)
    })
    .await?
    .map_err(|error: String| (StatusCode::SERVICE_UNAVAILABLE, error))
}

pub(crate) async fn camera_set_mode(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(mode): Json<camera::CameraModeSetting>,
) -> Result<Json<Value>, (StatusCode, String)> {
    // A running capture stops first, so the change can wait for the camera.
    let actual = camera_call(&state, move |settings| {
        camera::change_mode(&id, &mode, settings)
    })
    .await?
    .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    save_equipment_camera(&state).await?;
    serde_json::to_value(actual)
        .map(Json)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))
}

pub(crate) async fn camera_controls(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, String)> {
    camera_call(&state, move |settings| camera::controls(&id, settings))
        .await?
        .and_then(|controls| serde_json::to_value(controls).map_err(|error| error.to_string()))
        .map(Json)
        .map_err(|error| (StatusCode::SERVICE_UNAVAILABLE, error))
}

pub(crate) async fn camera_set_control(
    State(state): State<AppState>,
    Path((id, control_id)): Path<(String, String)>,
    Json(request): Json<CameraControlRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let value = camera_call(&state, move |settings| {
        camera::set_control(&id, &control_id, &request.value, settings)
    })
    .await?
    .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    save_equipment_camera(&state).await?;
    Ok(Json(value))
}

/// Stores a camera change in the current equipment profile (FR-CAP-007).
pub(crate) async fn save_equipment_camera(state: &AppState) -> Result<(), (StatusCode, String)> {
    equipment_api::save_camera(state)
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))
}

pub(crate) async fn camera_performance(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Json<Value> {
    Json(
        state
            .camera_settings
            .performance_for(&id)
            .unwrap_or(Value::Null),
    )
}

/// The disc radius of the last 10 s, or `null` (FR-DET-014).
pub(crate) async fn camera_radius(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Json<Value> {
    Json(state.camera_settings.radius_for(&id).unwrap_or(Value::Null))
}

/// The preview limits of one client (`preview.max_fps`, `preview.max_width`,
/// scope client; FR-SET-001, docs/08 §8.2).
#[derive(Deserialize)]
pub(crate) struct PreviewQuery {
    max_fps: Option<u32>,
    max_width: Option<u32>,
    #[serde(default)]
    framing: PreviewFraming,
}

/// How the preview stream separates its pictures (docs/17 §3.5.3).
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum PreviewFraming {
    /// `multipart/x-mixed-replace`, for an image element or another program.
    #[default]
    Multipart,
    /// The length of each picture (`u32`, little endian), then the picture.
    /// The UI reads this stream with `fetch`: WebKit does not close the
    /// connection of a multipart image that the page removes, and an image
    /// element does not report a stream that breaks (NFR-PORT-002).
    Length,
}

impl PreviewFraming {
    fn content_type(self) -> HeaderValue {
        HeaderValue::from_static(match self {
            Self::Multipart => "multipart/x-mixed-replace; boundary=oosst-frame",
            Self::Length => "application/octet-stream",
        })
    }

    /// The bytes before and after a picture of `length` bytes.
    fn around(self, length: usize) -> (bytes::Bytes, &'static [u8]) {
        match self {
            Self::Multipart => (
                format!(
                    "--oosst-frame\r\nContent-Type: image/jpeg\r\nContent-Length: {length}\r\n\r\n"
                )
                .into(),
                b"\r\n",
            ),
            // A JPEG of the camera has much less than 4 GB.
            Self::Length => (
                bytes::Bytes::copy_from_slice(
                    &u32::try_from(length).unwrap_or(u32::MAX).to_le_bytes(),
                ),
                b"",
            ),
        }
    }
}

/// The parts of a picture for the HTTP server. The server takes up to 16
/// parts before the connection has room for them. A picture in 16 parts thus
/// holds the next one back, so a client with a weak Wi-Fi signal does not
/// get pictures that are seconds old (NFR-LAT-002).
fn picture_parts(picture: Vec<u8>) -> impl Iterator<Item = bytes::Bytes> {
    const PARTS: usize = 16;
    let mut rest = bytes::Bytes::from(picture);
    let size = rest.len().div_ceil(PARTS).max(1);
    std::iter::from_fn(move || (!rest.is_empty()).then(|| rest.split_to(size.min(rest.len()))))
}

pub(crate) async fn camera_preview(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<PreviewQuery>,
    peer: Option<Extension<ConnectInfo<std::net::SocketAddr>>>,
    paired: Option<Extension<access::Paired>>,
) -> Response {
    let limits = match camera::preview::PreviewLimits::from_query(query.max_fps, query.max_width) {
        Ok(limits) => limits,
        Err(error) => return (StatusCode::BAD_REQUEST, error).into_response(),
    };
    // Each preview holds a thread, and the library reads need threads of
    // the same pool (NFR-REL-016).
    let peer = peer.map(|Extension(ConnectInfo(peer))| peer.ip());
    let Some(slot) = state.camera_settings.preview_slots.take(peer) else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "too many camera previews are open; close a preview and try again",
        )
            .into_response();
    };
    let (frames, mut receiver) = mpsc::channel::<Result<Vec<u8>, String>>(1);
    let settings = Arc::clone(&state.camera_settings);
    tokio::task::spawn_blocking(move || {
        let _slot = slot;
        if let Err(error) = camera::stream_preview(&id, &settings, frames.clone(), limits) {
            tracing::warn!(camera = id, %error, "Camera pipeline failed");
            let _ = frames.try_send(Err(error));
        }
    });
    // The answer starts with the first frame. A camera that gives none gives
    // an error with the reason, so the client can show it (NFR-USA-005).
    let mut first = tokio::select! {
        frame = receiver.recv() => frame,
        () = state.pairing.clients().revoked(paired.as_deref()) => None,
        () = time::sleep(camera::preview::FIRST_FRAME) => Some(Err(
            "The camera gives no usable picture. Check the USB cable and the camera mode.".to_owned(),
        )),
    };
    if let Some(Err(error)) = first {
        return (StatusCode::SERVICE_UNAVAILABLE, error).into_response();
    }
    let framing = query.framing;
    let stream = async_stream::stream! {
        loop {
            let frame = match first.take() {
                Some(frame) => Some(frame),
                None => tokio::select! {
                    frame = receiver.recv() => frame,
                    // The preview of a revoked client ends (FR-NET-006).
                    () = state.pairing.clients().revoked(paired.as_deref()) => break,
                },
            };
            let Some(frame) = frame else { break };
            match frame {
                Ok(frame) => {
                    let (before, after) = framing.around(frame.len());
                    yield Ok::<bytes::Bytes, std::io::Error>(before);
                    for part in picture_parts(frame) {
                        yield Ok(part);
                    }
                    if !after.is_empty() {
                        yield Ok(bytes::Bytes::from_static(after));
                    }
                }
                Err(error) => {
                    yield Err(std::io::Error::other(error));
                    break;
                }
            }
        }
    };
    let mut response = Response::new(Body::from_stream(stream));
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, framing.content_type());
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

pub(crate) async fn camera_detection(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let detection = camera_call(&state, move |settings| camera::detect_target(&id, settings))
        .await?
        .map_err(|error| (StatusCode::SERVICE_UNAVAILABLE, error))?;
    Ok(Json(match detection {
        Some(circle) => json!({
            "found": true,
            "center_x_px": circle.center_x_px,
            "center_y_px": circle.center_y_px,
            "radius_px": circle.radius_px,
            "confidence": circle.confidence,
            "quality": camera::detection_quality(
                &circle,
                state.camera_settings.tracking.app.load().gate.min_confidence,
            ),
        }),
        None => json!({"found": false}),
    }))
}

pub(crate) async fn camera_lock_scale(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<ScaleLockRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let target_json = target_data(&request.target_id)
        .ok_or_else(|| (StatusCode::BAD_REQUEST, "Unknown target id".to_owned()))?;
    let target: oosst_core::Target = serde_json::from_str(&target_json)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    let (camera_id, target_id) = (id.clone(), request.target_id.clone());
    let turn = calibration_sync::turn(&state).await;
    let calibration = camera_call(&state, move |settings| {
        camera::lock_scale(&camera_id, &target_id, target.black.diameter_mm, settings)
    })
    .await?
    .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    calibration_sync::record(
        &state,
        &turn,
        &id,
        &request.target_id,
        history::calibration::VersionReason::Wizard,
        calibration_sync::CameraChange::Scale,
    )
    .await
    .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?;
    // The lock measures no zero. The new version keeps the zero that the
    // target had, and the settings entry agrees with the version.
    let stored = state
        .camera_settings
        .calibration_for(&id, &request.target_id)
        .unwrap_or(calibration);
    serde_json::to_value(stored)
        .map(Json)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))
}

pub(crate) async fn camera_set_zero(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<ZeroCalibrationRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    crate::wizard_api::expect_no_zeroing(&state)
        .await
        .map_err(|error| (StatusCode::CONFLICT, error))?;
    let zero = oosst_core::AimPosition {
        x_mm: request.zero_x_mm,
        y_mm: request.zero_y_mm,
    };
    // A session with this camera and target gets the change as a zero change
    // from now on, so its later corrections know it (docs/10 §6.6).
    let _turn = match crate::zero::set_in_session(&state, &id, &request.target_id, zero).await? {
        crate::zero::TypedZero::Applied => {
            let stored = state
                .camera_settings
                .calibration_for(&id, &request.target_id);
            return serde_json::to_value(stored)
                .map(Json)
                .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()));
        }
        crate::zero::TypedZero::NoSession(turn) => turn,
    };
    let (camera_id, target_id) = (id.clone(), request.target_id.clone());
    let turn = calibration_sync::turn(&state).await;
    let calibration = camera_call(&state, move |settings| {
        camera::set_zero(
            &camera_id,
            &target_id,
            request.zero_x_mm,
            request.zero_y_mm,
            settings,
        )
    })
    .await?
    .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    calibration_sync::record(
        &state,
        &turn,
        &id,
        &request.target_id,
        history::calibration::VersionReason::Manual,
        calibration_sync::CameraChange::Zero,
    )
    .await
    .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?;
    serde_json::to_value(calibration)
        .map(Json)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::picture_parts;

    /// NFR-LAT-002: a picture has at most 16 parts, and no byte is lost.
    #[test]
    fn nfr_lat_002_the_parts_of_a_picture_are_the_picture() {
        for size in [0_usize, 1, 15, 16, 17, 4095, 40_001] {
            let picture: Vec<u8> = (0..size).map(|index| (index % 251) as u8).collect();
            let parts: Vec<_> = picture_parts(picture.clone()).collect();
            assert!(parts.len() <= 16, "{size} bytes: {} parts", parts.len());
            assert!(parts.iter().all(|part| !part.is_empty()));
            assert_eq!(parts.concat(), picture);
        }
    }
}
