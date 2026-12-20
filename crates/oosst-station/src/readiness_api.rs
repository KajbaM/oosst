//! `GET /api/v1/readiness?target_id=…` (FR-PRO-003, FR-CAL-016; docs/13 §3).
//!
//! The readiness checklist: camera (link and frame rate), microphone,
//! calibration (age, target, scale lock) and free disk space. Each item has
//! `status` `ok`, `warn` or `fail`. The rules are in `oosst_core::readiness`.

use crate::shooters_api::{blocking, ApiError};
use crate::AppState;
use axum::{
    extract::{Query, State},
    http::StatusCode,
    Json,
};
use oosst_core::geometry::CalibrationParams;
use oosst_core::readiness::{
    calibration_warnings, disk_low, unix_seconds, CalibrationFacts, CalibrationWarning,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

#[derive(Deserialize)]
pub struct ReadinessQuery {
    target_id: Option<String>,
}

/// Free bytes of the file system that holds `path` (Unix); `None` when the
/// station cannot read it.
#[cfg(unix)]
pub fn free_bytes(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let folder = if path.is_dir() { path } else { path.parent()? };
    let name = std::ffi::CString::new(folder.as_os_str().as_bytes()).ok()?;
    let mut stats = std::mem::MaybeUninit::<libc::statvfs>::zeroed();
    // SAFETY: `name` is a valid NUL-terminated path and `stats` points to
    // writable memory of the right size; the result is read only on success.
    let result = unsafe { libc::statvfs(name.as_ptr(), stats.as_mut_ptr()) };
    if result != 0 {
        return None;
    }
    // SAFETY: statvfs returned 0, so it wrote the structure.
    let stats = unsafe { stats.assume_init() };
    #[allow(clippy::unnecessary_cast)]
    Some(stats.f_bavail as u64 * stats.f_frsize as u64)
}

/// Free bytes of the volume that holds `path` (Windows); `None` when the
/// station cannot read it.
#[cfg(windows)]
pub fn free_bytes(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let folder = if path.is_dir() { path } else { path.parent()? };
    let name: Vec<u16> = folder
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut available = 0_u64;
    // SAFETY: `name` is a NUL-terminated UTF-16 path, `available` is
    // writable, and the API accepts null for the two other outputs.
    let result = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            name.as_ptr(),
            &mut available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (result != 0).then_some(available)
}

#[cfg(not(any(unix, windows)))]
pub fn free_bytes(_path: &Path) -> Option<u64> {
    None
}

fn unix_now_s() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        })
}

fn camera_item(state: &AppState) -> Value {
    let selected = state.camera_settings.snapshot().selected_device_id;
    let link = state.camera_settings.link.snapshot();
    let link = serde_json::to_value(&link).unwrap_or(Value::Null);
    let performance = selected
        .as_deref()
        .and_then(|id| state.camera_settings.performance_for(id))
        .unwrap_or(Value::Null);
    let rate = performance["rate"].clone();
    // Flickering light (FR-PAR-011) is a warning, as a low or a high frame
    // rate is (FR-CAP-012).
    let flicker = performance["flicker"].clone();
    let rate_high = rate["high"] == true;
    let status = if selected.is_none() || link["status"] == "lost" {
        "fail"
    } else if rate["low"] == true || rate_high || flicker["warn"] == true {
        "warn"
    } else {
        "ok"
    };
    json!({
        "status": status,
        "device_id": selected,
        "link": link["status"],
        "requested_fps": rate["requested_fps"],
        "delivered_fps": rate["delivered_fps"],
        "rate_high": rate_high,
        "flicker": flicker,
    })
}

fn microphone_item(state: &AppState) -> Value {
    let audio = state.audio.status();
    let link = audio["link"]["status"].clone();
    let status = if audio["running"] == true && link == "connected" {
        "ok"
    } else if link == "lost" || audio["input"].is_null() {
        "fail"
    } else {
        "warn"
    };
    json!({"status": status, "device_id": audio["input"]["id"], "link": link})
}

fn warning_json(warnings: &[CalibrationWarning]) -> Value {
    json!(warnings)
}

/// `GET /api/v1/readiness?target_id=…`.
pub async fn readiness(
    State(state): State<AppState>,
    Query(query): Query<ReadinessQuery>,
) -> Result<Json<Value>, ApiError> {
    let Some(target_id) = query.target_id.filter(|id| !id.is_empty()) else {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_args",
            "target_id is required",
        ));
    };
    let settings = state.app_settings.current();
    let max_age_days = settings.ui.footer.calibration_age_warn_days;
    let min_free_mb = settings.storage.min_free_mb;
    let camera = camera_item(&state);
    let microphone = microphone_item(&state);
    let selected_equipment = state.camera_settings.equipment().map(|(id, _)| id);
    let history = state.history.clone();
    let now_s = unix_now_s();
    let (calibration, disk) = blocking(move || {
        let Some(history) = history else {
            return Ok((
                json!({"status": "fail", "warnings": [{"kind": "missing"}], "age_days": null}),
                json!({"status": "fail", "free_bytes": null, "min_free_bytes": u64::from(min_free_mb) * 1024 * 1024}),
            ));
        };
        let equipment = match selected_equipment {
            Some(id) => Some(id),
            None => history.default_equipment_id()?,
        };
        let current = match equipment.as_deref() {
            Some(id) => history.calibration_current(id, &target_id)?,
            None => None,
        };
        let version = current
            .as_ref()
            .map(|current| current["version"].clone())
            .filter(|version| !version.is_null());
        let params: Option<CalibrationParams> = version
            .as_ref()
            .and_then(|version| serde_json::from_value(version["params"].clone()).ok());
        let others = match equipment.as_deref() {
            Some(id) => history.calibrated_targets(id)?,
            None => Vec::new(),
        };
        let created_s = version
            .as_ref()
            .and_then(|version| version["created_utc"].as_str())
            .and_then(unix_seconds);
        let facts = CalibrationFacts {
            version_created_s: created_s,
            scale_mode: params.as_ref().map(|p| p.scale.mode).unwrap_or_default(),
            s_locked: params.as_ref().and_then(|p| p.scale.s_locked),
            other_target_calibrated: others.iter().any(|other| other != &target_id),
        };
        let warnings = calibration_warnings(&facts, now_s, max_age_days);
        let missing = warnings
            .iter()
            .any(|w| matches!(w, CalibrationWarning::Missing | CalibrationWarning::TargetChanged));
        let calibration = json!({
            "status": if missing { "fail" } else if warnings.is_empty() { "ok" } else { "warn" },
            "warnings": warning_json(&warnings),
            "age_days": created_s.map(|created| (now_s - created).max(0) / 86_400),
            "version_id": version.as_ref().map(|version| version["id"].clone()),
            "max_age_days": max_age_days,
        });
        let free = free_bytes(history.path());
        let min_free_bytes = u64::from(min_free_mb) * 1024 * 1024;
        let disk = json!({
            "status": match free {
                None => "warn",
                Some(bytes) if disk_low(bytes, min_free_mb) => "fail",
                Some(_) => "ok",
            },
            "free_bytes": free,
            "min_free_bytes": min_free_bytes,
        });
        Ok((calibration, disk))
    })
    .await?;
    Ok(Json(json!({
        "camera": camera,
        "microphone": microphone,
        "calibration": calibration,
        "disk": disk,
    })))
}
