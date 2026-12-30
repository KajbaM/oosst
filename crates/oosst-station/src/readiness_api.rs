//! `GET /api/v1/readiness?target_id=…` (FR-PRO-003, FR-CAL-016; docs/13 §3).
//!
//! The readiness checklist: camera (link and frame rate), microphone,
//! calibration (age, target, scale lock), free disk space and the selected
//! sensors. Each item has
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

/// Why a device that is connected gives no data, for example a privacy
/// setting of Windows (NFR-USA-005). `error` is the error of the capture
/// itself, `null` without one. A device that is not connected gives `null`:
/// the next step is then to connect it.
fn device_error(link: &Value, error: &Value) -> Value {
    if link["present"] == false {
        return Value::Null;
    }
    match link["status"].as_str() {
        Some("lost") if error.is_null() => link["last_error"].clone(),
        Some("connected") => Value::Null,
        _ => error.clone(),
    }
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
    // The camera does not have its saved mode now (FR-CAP-002).
    let mode_fallback = selected
        .as_deref()
        .and_then(|id| state.camera_settings.mode_fallback(id));
    // Without a session no capture runs, so only the device watcher knows
    // that the camera is not connected (NFR-USA-005).
    let away = link["present"] == false;
    let status = if selected.is_none() || link["status"] == "lost" || away {
        "fail"
    } else if mode_fallback.is_some() || rate["low"] == true || rate_high || flicker["warn"] == true
    {
        "warn"
    } else {
        "ok"
    };
    json!({
        "status": status,
        "device_id": selected,
        "link": link["status"],
        "present": link["present"],
        "error": device_error(&link, &Value::Null),
        "requested_fps": rate["requested_fps"],
        "delivered_fps": rate["delivered_fps"],
        "rate_high": rate_high,
        "usb_limit": rate["usb_limit"],
        "flicker": flicker,
        "mode_fallback": mode_fallback.map(|(saved, used)| json!({
            "saved": crate::camera::bandwidth::describe(&saved),
            "used": crate::camera::bandwidth::describe(&used),
        })),
    })
}

fn microphone_item(state: &AppState) -> Value {
    microphone_facts(&state.audio.status())
}

/// The microphone item from the audio status. An idle microphone is ready,
/// as an idle camera: a camera session opens it (FR-CAP-009).
fn microphone_facts(audio: &Value) -> Value {
    let link = &audio["link"];
    let error = device_error(link, &audio["error"]);
    let stopped = audio["stopped_by_user"] == true;
    let running = audio["running"] == true && link["status"] == "connected";
    let status = if running {
        "ok"
    } else if link["status"] == "lost" || link["present"] == false || !error.is_null() {
        "fail"
    } else if link["status"] == "idle" && link["present"] == true && !stopped {
        "ok"
    } else {
        "warn"
    };
    let input = &audio["input"]["id"];
    let device_id = if input.is_null() {
        &link["device_id"]
    } else {
        input
    };
    // The microphone that gives the sound (FR-CAP-014).
    let used = &audio["input"]["device"]["name"];
    let name = if used.is_null() {
        &audio["input"]["name"]
    } else {
        used
    };
    json!({
        "status": status, "device_id": device_id, "name": name, "link": link["status"], "running": running,
        "present": link["present"], "stopped_by_user": stopped, "error": error,
    })
}

fn warning_json(warnings: &[CalibrationWarning]) -> Value {
    json!(warnings)
}

/// The calibration item of a station with simulated devices (FR-PRO-003).
/// The simulated camera uses the calibration of the scenario, and the station
/// stores no version of it (`calibration_sync`). `None` with a real camera,
/// with a version of the wizard, and without a scale for the target: then the
/// versions of the library decide.
fn simulated_calibration(state: &AppState, target_id: &str, max_age_days: u32) -> Option<Value> {
    let settings = &state.camera_settings;
    settings.simulator()?;
    if settings.calibration_version(target_id).is_some() || !settings.has_scale(target_id) {
        return None;
    }
    Some(json!({
        "status": "ok",
        "warnings": [],
        "age_days": null,
        "version_id": null,
        "max_age_days": max_age_days,
        "simulated": true,
    }))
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
    let selected = state.camera_settings.snapshot().selected_device_id;
    let camera_id = match state.camera_settings.simulator() {
        Some(_) => None,
        None => selected.clone(),
    };
    let has_scale = selected.is_none() || state.camera_settings.has_scale(&target_id);
    let black_radius_mm = crate::target_data(&target_id)
        .and_then(|json| serde_json::from_str::<oosst_core::Target>(&json).ok())
        .map(|target| target.black.diameter_mm / 2.0);
    let simulated = simulated_calibration(&state, &target_id, max_age_days);
    let history = state.history.clone();
    let now_s = unix_now_s();
    let (calibration, disk) = blocking(move || {
        let Some(history) = history else {
            return Ok((
                simulated.unwrap_or_else(
                    || json!({"status": "fail", "warnings": [{"kind": "missing"}], "age_days": null}),
                ),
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
            .filter(|version| !version.is_null())
            // The values of another camera are not valid (FR-CAL-015).
            .filter(|version| {
                let owner = version["params"]["camera_id"].as_str();
                owner.is_none() || camera_id.is_none() || owner == camera_id.as_deref()
            });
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
            has_scale,
            r_ref_mm: params.as_ref().and_then(|p| p.scale.r_ref_mm),
            black_radius_mm,
        };
        let warnings = calibration_warnings(&facts, now_s, max_age_days);
        let missing = warnings.iter().any(CalibrationWarning::is_failure);
        let calibration = json!({
            "status": if missing { "fail" } else if warnings.is_empty() { "ok" } else { "warn" },
            "warnings": warning_json(&warnings),
            "age_days": created_s.map(|created| (now_s - created).max(0) / 86_400),
            "version_id": version.as_ref().map(|version| version["id"].clone()),
            "max_age_days": max_age_days,
        });
        let calibration = simulated.unwrap_or(calibration);
        // SQLite uses the pages of deleted sessions again (NFR-REL-014).
        let room = history.room_bytes();
        let free = room.map(|(free, reusable)| free.saturating_add(reusable));
        let min_free_bytes = u64::from(min_free_mb) * 1024 * 1024;
        let disk = json!({
            "status": match free {
                None => "warn",
                Some(bytes) if disk_low(bytes, min_free_mb) => "fail",
                Some(_) => "ok",
            },
            "free_bytes": free,
            "reusable_bytes": room.map(|(_, reusable)| reusable),
            "min_free_bytes": min_free_bytes,
        });
        Ok((calibration, disk))
    })
    .await?;
    let mut items = json!({
        "camera": camera,
        "microphone": microphone,
        "calibration": calibration,
        "disk": disk,
    });
    // Only with a selected sensor (FR-SEN-006).
    if let Some(sensors) = crate::sensors::readiness(&state.sensors) {
        items["sensors"] = sensors;
    }
    Ok(Json(items))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCKED: &str = "Windows blocks access to the microphone.";

    /// FR-PRO-003, NFR-USA-005: found in the Windows 11 VM on 2026-12-23. A
    /// start with a blocked microphone leaves the link idle, and the
    /// checklist did not show the cause.
    #[test]
    fn fr_pro_003_a_blocked_microphone_fails_with_its_cause() {
        let audio = |running: bool, link: Value, error: Value| json!({"running": running, "input": {"id": "default"}, "link": link, "error": error});
        let start = microphone_facts(&audio(
            false,
            json!({"status": "idle", "present": true, "last_error": null}),
            json!(BLOCKED),
        ));
        assert_eq!(
            (&start["status"], &start["error"]),
            (&json!("fail"), &json!(BLOCKED))
        );
        let during = microphone_facts(&audio(
            false,
            json!({"status": "lost", "present": true, "last_error": BLOCKED}),
            Value::Null,
        ));
        assert_eq!(
            (&during["status"], &during["error"]),
            (&json!("fail"), &json!(BLOCKED))
        );
        // The microphone is back: the link keeps the text of the last loss.
        let back = microphone_facts(&audio(
            true,
            json!({"status": "connected", "present": true, "last_error": BLOCKED}),
            Value::Null,
        ));
        assert_eq!(
            (&back["status"], &back["error"]),
            (&json!("ok"), &Value::Null)
        );
    }

    /// FR-PRO-003, FR-CAP-009: before the first capture the checklist showed
    /// "No microphone is selected", also with a connected microphone.
    #[test]
    fn fr_pro_003_an_idle_microphone_is_ready_when_a_session_opens_it() {
        let idle = |present: Value, stopped: bool| {
            microphone_facts(&json!({
                "running": false, "input": null, "error": null, "stopped_by_user": stopped,
                "link": {"status": "idle", "present": present, "device_id": "auto"},
            }))
        };
        let ready = idle(json!(true), false);
        assert_eq!(
            (&ready["status"], &ready["device_id"], &ready["running"]),
            (&json!("ok"), &json!("auto"), &json!(false))
        );
        // The user stopped it: a session does not open it.
        assert_eq!(idle(json!(true), true)["status"], "warn");
        assert_eq!(idle(json!(false), false)["status"], "fail");
        // Before the first presence check.
        assert_eq!(idle(Value::Null, false)["status"], "warn");
    }

    /// FR-CAP-014: the checklist names the microphone that gives the sound.
    #[test]
    fn fr_cap_014_the_checklist_has_the_name_of_the_microphone() {
        let name = |input: Value| {
            microphone_facts(
                &json!({"running": true, "link": {"status": "connected"}, "input": input}),
            )["name"]
                .clone()
        };
        let default = json!({"id": "default", "name": "System default input"});
        assert_eq!(name(default.clone()), "System default input");
        let mut used = default;
        used["device"] = json!({"id": "mic:Headset", "name": "Headset"});
        assert_eq!(name(used), "Headset");
        assert_eq!(name(Value::Null), Value::Null);
    }

    /// An unplugged device has no cause text: the user connects it again.
    #[test]
    fn fr_pro_003_an_unplugged_device_has_no_cause() {
        let link = json!({"status": "lost", "present": false, "last_error": "gone"});
        assert_eq!(device_error(&link, &Value::Null), Value::Null);
        assert_eq!(device_error(&link, &json!("gone")), Value::Null);
        let refused = json!({"status": "lost", "present": true, "last_error": "refused"});
        assert_eq!(device_error(&refused, &Value::Null), json!("refused"));
    }
}
