//! The HTTP router of the station and its request layers (docs/17 §4).

use crate::{
    about_api, access, archive_api, audio_api::*, calibration_api, camera_api::*, comparisons_api,
    data_api, diagnostics, disciplines, equipment_api, history_api::*, hub_mode, hub_pairing,
    hub_range, hub_relay, hub_stations_api, images_api, info, network_api, notes_api, pairing_api,
    presets_api, ranges_api, readiness_api, security, sensors, session_api, sessions_api,
    settings_api::*, settings_transfer, shooters_api, sim, sources, targets_api, web_assets,
    wizard_api, ws, zero, AppState,
};
use axum::{
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Router,
};
use std::sync::Arc;

/// The largest request body of the API (NFR-SEC-003). A larger body gets
/// 413 before a handler reads it. Only the session file import
/// (`POST /api/v1/history/import`) has a larger limit.
pub(crate) const API_BODY_LIMIT: usize = 2 * 1024 * 1024;

/// The longest text of a refusal that the station copies into the
/// error message. A serde message is short; a longer text is cut.
pub(crate) const REJECTION_TEXT_LIMIT: usize = 4 * 1024;

/// Gives each error answer the error body of docs/17 §4 (FR-NET-008,
/// NFR-SEC-003). axum and the older handlers answer with plain text, or
/// with no body (405). An answer with another content type stays as it is.
/// - 413 (the body limit) becomes 413 `too_large`.
/// - 422 (the JSON body does not match the type of the route), 415 (a body
///   without the JSON content type) and 400 become 400 `invalid_args` with
///   the text as the message.
/// - Each other status stays, with its code and the text as the message.
pub(crate) async fn refusals_as_json(response: Response) -> Response {
    let mut status = response.status();
    let content_type = response.headers().get(header::CONTENT_TYPE);
    let no_error_body = content_type.is_none_or(|value| {
        value
            .to_str()
            .is_ok_and(|value| value.starts_with("text/plain"))
    });
    if !(status.is_client_error() || status.is_server_error()) || !no_error_body {
        return response;
    }
    if status == StatusCode::PAYLOAD_TOO_LARGE {
        return shooters_api::ApiError::new(
            status,
            error_code(status),
            "the request body is larger than the limit of this route",
        )
        .into_response();
    }
    if matches!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY | StatusCode::UNSUPPORTED_MEDIA_TYPE
    ) {
        status = StatusCode::BAD_REQUEST;
    }
    let (parts, body) = response.into_parts();
    let text = axum::body::to_bytes(body, REJECTION_TEXT_LIMIT)
        .await
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_else(|_| "the error text is too long".to_owned());
    let message = if text.is_empty() {
        status.canonical_reason().unwrap_or("error").to_owned()
    } else {
        text
    };
    let mut answer =
        shooters_api::ApiError::new(status, error_code(status), message).into_response();
    // For example `Allow` of a 405 and `Retry-After`.
    for (name, value) in &parts.headers {
        if name != header::CONTENT_TYPE && name != header::CONTENT_LENGTH {
            answer.headers_mut().append(name, value.clone());
        }
    }
    answer
}

/// The `error.code` of a status when the handler gives none (docs/17 §4).
pub(crate) fn error_code(status: StatusCode) -> &'static str {
    match status {
        StatusCode::BAD_REQUEST => "invalid_args",
        StatusCode::UNAUTHORIZED => "unauthorized",
        StatusCode::FORBIDDEN => "not_allowed",
        StatusCode::NOT_FOUND => "not_found",
        StatusCode::METHOD_NOT_ALLOWED => "method_not_allowed",
        StatusCode::CONFLICT => "invalid_state",
        StatusCode::GONE => "gone",
        StatusCode::PAYLOAD_TOO_LARGE => "too_large",
        StatusCode::TOO_MANY_REQUESTS => "rate_limited",
        StatusCode::SERVICE_UNAVAILABLE => "unavailable",
        other if other.is_client_error() => "invalid_args",
        _ => "internal",
    }
}

/// The only route whose body is not a JSON document: a session file.
pub(crate) const FILE_ROUTE: &str = "/api/v1/history/import";

/// The pairing routes (docs/17 §4.8).
const PAIRING_ROUTES: &str = "/api/v1/pairing/";

/// Refuses an API body that is not a JSON object with 400 `invalid_args`
/// (NFR-SEC-003). serde also reads a struct from a JSON array, so without
/// this check the body `[]` is a request with only default values. An
/// empty body passes: the handler decides if it needs one.
pub(crate) async fn json_object_body(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    if request.uri().path() == FILE_ROUTE {
        return next.run(request).await;
    }
    // A client without a token can call the pairing routes, so the station
    // holds only a small body for them (NFR-SEC-003).
    let limit = if request.uri().path().starts_with(PAIRING_ROUTES) {
        crate::pairing_api::MAX_BODY
    } else {
        API_BODY_LIMIT
    };
    let (parts, body) = request.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, limit).await else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };
    let first = bytes.iter().find(|byte| !byte.is_ascii_whitespace());
    if first.is_some_and(|byte| *byte != b'{') {
        return shooters_api::ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_args",
            "the request body must be a JSON object",
        )
        .into_response();
    }
    next.run(axum::extract::Request::from_parts(parts, bytes.into()))
        .await
}

/// Runs each request that changes something in its own task, so it does
/// not end with the connection (NFR-REL-015). The HTTP server drops the
/// future of a request when its client leaves, and a change of more than
/// one step then stays half done.
pub(crate) async fn change_task(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    if request.method().is_safe() {
        return next.run(request).await;
    }
    tokio::spawn(next.run(request))
        .await
        .unwrap_or_else(|error| {
            tracing::error!(%error, "a request ended with an internal error");
            shooters_api::ApiError::internal("the station had an internal error").into_response()
        })
}

/// The station HTTP router behind the Origin/Host guard (FR-NET-009) and
/// the permission table (FR-NET-003). Serve it with the peer address
/// (`into_make_service_with_connect_info`); without it each request has
/// no role.
pub(crate) fn router(state: AppState, policy: security::SharedPolicy) -> Router {
    let guard = security::Guard {
        policy,
        stats: Arc::clone(&state.stats),
    };
    Router::new()
        .route("/api/v1/info", get(info))
        .route("/api/v1/about", get(about_api::about))
        .route("/api/v1/about/license", get(about_api::license))
        .route("/api/v1/about/third-party", get(about_api::third_party))
        .route("/api/v1/diagnostics/bundle", get(about_api::bundle))
        .route(
            "/api/v1/diagnostics/camera-images",
            get(images_api::status)
                .post(images_api::start)
                .delete(images_api::delete),
        )
        .route(
            "/api/v1/diagnostics/camera-images/file",
            get(images_api::file),
        )
        .route("/api/v1/network", get(network_api::info))
        .route("/api/v1/devices/audio", get(audio_devices))
        .route("/api/v1/audio", get(audio_status))
        .route("/api/v1/audio/start", post(audio_start))
        .route("/api/v1/audio/stop", post(audio_stop))
        .route("/api/v1/audio/threshold", put(audio_set_threshold))
        .route("/api/v1/audio/peak/reset", post(audio_reset_peak))
        .route("/api/v1/audio/preset", put(audio_set_preset))
        .route("/api/v1/audio/what-if", post(audio_what_if))
        .route("/api/v1/audio/envelope", get(audio_envelope))
        .route("/api/v1/audio/snippets/{id}", get(audio_snippet))
        .route(
            "/api/v1/audio/fingerprint/teach",
            post(audio_start_teach).delete(audio_cancel_teach),
        )
        .route(
            "/api/v1/audio/fingerprint/teach/finish",
            post(audio_finish_teach),
        )
        .route(
            "/api/v1/audio/fingerprint/{fire_kind}",
            axum::routing::delete(audio_delete_fingerprint),
        )
        .route("/api/v1/diagnostics", get(diagnostics::diagnostics))
        .route("/api/v1/readiness", get(readiness_api::readiness))
        .route("/api/v1/settings", get(settings))
        .route("/api/v1/settings/schema", get(settings_schema))
        .route(
            "/api/v1/settings/app",
            get(app_settings_get).patch(app_settings_patch),
        )
        .route("/api/v1/settings/export", get(settings_transfer::export))
        .route(
            "/api/v1/settings/import",
            axum::routing::post(settings_transfer::import),
        )
        .route("/api/v1/settings/camera", put(select_camera))
        .route(
            "/api/v1/settings/trace",
            get(trace_settings).put(update_trace_settings),
        )
        .route("/api/v1/devices/sources", get(sources::list))
        .route("/api/v1/devices/sensors", get(sensors::transports))
        .route(
            "/api/v1/devices/sensors/{id}",
            put(sensors::select).delete(sensors::forget),
        )
        .route("/api/v1/devices/cameras", get(cameras))
        .route("/api/v1/devices/cameras/{id}/modes", get(camera_modes))
        .route("/api/v1/devices/cameras/{id}/mode", put(camera_set_mode))
        .route("/api/v1/devices/cameras/{id}/preview", get(camera_preview))
        .route(
            "/api/v1/devices/cameras/{id}/performance",
            get(camera_performance),
        )
        .route("/api/v1/devices/cameras/{id}/radius", get(camera_radius))
        .route(
            "/api/v1/devices/cameras/{id}/detection",
            get(camera_detection),
        )
        .route(
            "/api/v1/devices/cameras/{id}/calibration/scale",
            post(camera_lock_scale),
        )
        .route(
            "/api/v1/devices/cameras/{id}/calibration/zero",
            put(camera_set_zero),
        )
        .route(
            "/api/v1/devices/cameras/{id}/controls",
            get(camera_controls),
        )
        .route(
            "/api/v1/devices/cameras/{id}/controls/{control_id}",
            put(camera_set_control),
        )
        .route(
            "/api/v1/targets",
            get(targets_api::list).post(targets_api::create),
        )
        .route(
            "/api/v1/targets/import",
            axum::routing::post(targets_api::import),
        )
        .route(
            "/api/v1/targets/{id}",
            get(targets_api::get)
                .patch(targets_api::update)
                .delete(targets_api::delete),
        )
        .route("/api/v1/targets/{id}/export", get(targets_api::export))
        .route(
            "/api/v1/session",
            get(session_api::session).post(session_api::new_session),
        )
        .route("/api/v1/disciplines", get(disciplines::list))
        .route(
            "/api/v1/comparisons",
            get(comparisons_api::get)
                .put(comparisons_api::put)
                .delete(comparisons_api::delete),
        )
        .route(
            "/api/v1/presets",
            get(presets_api::list).post(presets_api::create),
        )
        .route("/api/v1/presets/import", post(presets_api::import))
        .route(
            "/api/v1/presets/{id}",
            get(presets_api::get)
                .patch(presets_api::update)
                .delete(presets_api::delete),
        )
        .route("/api/v1/presets/{id}/export", get(presets_api::export))
        .route("/api/v1/history/sessions", get(history_sessions))
        .route(
            "/api/v1/history/sessions/{id}",
            get(history_session).delete(sessions_api::delete),
        )
        .route(
            "/api/v1/history/sessions/{id}/restore",
            post(sessions_api::restore),
        )
        .route(
            "/api/v1/history/sessions/{id}/metrics",
            get(history_metrics),
        )
        .route(
            "/api/v1/history/sessions/{id}/shots/{number}",
            get(history_shot),
        )
        .route("/api/v1/history/progress", get(history_progress))
        .route("/api/v1/history/results", get(history_results))
        .route("/api/v1/history/sessions/{id}/traces", get(history_traces))
        .route(
            "/api/v1/history/sessions/{id}/export.oosst",
            get(archive_api::export),
        )
        .route("/api/v1/data", get(data_api::get))
        .route("/api/v1/data/backup", axum::routing::post(data_api::backup))
        .route(
            "/api/v1/data/backups/{name}",
            axum::routing::delete(data_api::delete_backup),
        )
        .route(
            "/api/v1/data/restore",
            axum::routing::post(data_api::restore),
        )
        .route(
            "/api/v1/data/delete-sessions",
            axum::routing::post(data_api::delete_sessions),
        )
        .route(
            "/api/v1/history/import",
            // It reads the body part by part, with a limit of its own.
            axum::routing::post(archive_api::import),
        )
        .route(
            "/api/v1/history/sessions/{id}/episodes/{number}",
            get(history_episode),
        )
        .route("/api/v1/sessions", get(sessions_api::list))
        .route(
            "/api/v1/sessions/{id}",
            get(sessions_api::get).patch(sessions_api::update),
        )
        .route(
            "/api/v1/sessions/{id}/annotations",
            get(notes_api::list).post(notes_api::add),
        )
        .route(
            "/api/v1/sessions/{id}/annotations/{annotation_id}",
            axum::routing::patch(notes_api::edit).delete(notes_api::delete),
        )
        .route("/api/v1/sessions/{id}/shots", get(sessions_api::shots))
        .route("/api/v1/sessions/{id}/series", get(sessions_api::series))
        .route("/api/v1/sessions/{id}/phases", get(sessions_api::phases))
        .route(
            "/api/v1/sessions/{id}/episodes",
            get(sessions_api::episodes),
        )
        .route(
            "/api/v1/sessions/{id}/sound-events",
            get(sessions_api::sound_events),
        )
        .route("/api/v1/sessions/{id}/audit", get(sessions_api::audit))
        .route("/api/v1/live/aim", get(ranges_api::live_aim))
        .route("/api/v1/sessions/{id}/aim", get(ranges_api::session_aim))
        .route(
            "/api/v1/sessions/{id}/stats",
            get(ranges_api::session_stats),
        )
        .route("/api/v1/sessions/{id}/streams", get(sessions_api::streams))
        .route(
            "/api/v1/sessions/{id}/streams/{stream_id}/chunks",
            get(sessions_api::chunks),
        )
        .route(
            "/api/v1/sessions/{id}/attachments/{aid}",
            get(sessions_api::attachment),
        )
        .route(
            "/api/v1/sessions/{id}/recompute",
            post(sessions_api::recompute),
        )
        .route(
            "/api/v1/sessions/{id}/correct-shot",
            post(sessions_api::correct_shot),
        )
        .route(
            "/api/v1/sessions/{id}/shot-delay",
            post(sessions_api::shot_delay),
        )
        .route(
            "/api/v1/sessions/{id}/exclude-shot",
            post(sessions_api::exclude_shot),
        )
        .route(
            "/api/v1/sessions/{id}/set-kind",
            post(sessions_api::set_kind),
        )
        .route(
            "/api/v1/sessions/{id}/recalibrate",
            post(sessions_api::recalibrate),
        )
        .route(
            "/api/v1/shooters",
            get(shooters_api::list).post(shooters_api::create),
        )
        .route(
            "/api/v1/shooters/{id}",
            get(shooters_api::get)
                .patch(shooters_api::update)
                .delete(shooters_api::delete),
        )
        .route(
            "/api/v1/equipment",
            get(equipment_api::list).post(equipment_api::create),
        )
        .route("/api/v1/equipment/current", put(equipment_api::select))
        .route(
            "/api/v1/equipment/{id}",
            get(equipment_api::get)
                .patch(equipment_api::update)
                .delete(equipment_api::delete),
        )
        .route("/api/v1/calibration-profiles", get(calibration_api::list))
        .route(
            "/api/v1/calibration-profiles/current",
            get(calibration_api::current).patch(calibration_api::update_current),
        )
        .route(
            "/api/v1/calibration-profiles/{id}",
            get(calibration_api::get).patch(calibration_api::restore),
        )
        .route(
            "/api/v1/calibration-profiles/{id}/versions",
            get(calibration_api::versions),
        )
        .route(
            "/api/v1/calibration/wizard",
            get(wizard_api::get)
                .post(wizard_api::start)
                .delete(wizard_api::stop),
        )
        .route(
            "/api/v1/calibration/wizard/accept",
            post(wizard_api::accept),
        )
        .route("/api/v1/calibration/wizard/retry", post(wizard_api::retry))
        .route("/api/v1/calibration/wizard/skip", post(wizard_api::skip))
        .route("/api/v1/session/action", post(session_api::action))
        .route(
            "/api/v1/session/camera-shot",
            post(session_api::camera_shot),
        )
        .route(
            "/api/v1/session/correct-shot",
            post(session_api::correct_shot),
        )
        .route("/api/v1/session/zero", post(zero::change_zero))
        .route("/api/v1/simulator", get(sim::api::status))
        .route("/api/v1/simulator/truth", get(sim::api::truth))
        .route("/api/v1/simulator/events", post(sim::api::inject))
        .route(
            "/api/v1/pairing",
            axum::routing::delete(pairing_api::cancel),
        )
        .route("/api/v1/pairing/start", post(pairing_api::start))
        .route("/api/v1/pairing/complete", post(pairing_api::complete))
        .route(
            "/api/v1/pairing/claim",
            get(pairing_api::claim_status).post(pairing_api::claim),
        )
        .route("/api/v1/pairing/me", get(pairing_api::me))
        .route("/api/v1/pairing/clients", get(pairing_api::clients))
        .route(
            "/api/v1/pairing/clients/{client_id}",
            axum::routing::delete(pairing_api::revoke),
        )
        .route(
            "/api/v1/hub/stations",
            get(hub_stations_api::list).post(hub_stations_api::add),
        )
        .route(
            "/api/v1/hub/stations/{station_id}",
            axum::routing::delete(hub_stations_api::remove),
        )
        .route(
            "/api/v1/hub/stations/{station_id}/pair",
            post(hub_pairing::pair),
        )
        .route(
            "/api/v1/hub/stations/{station_id}/targets/{target_id}",
            get(hub_stations_api::target),
        )
        .route(
            "/api/v1/hub/stations/{station_id}/session",
            get(hub_stations_api::session),
        )
        .route(
            "/api/v1/hub/stations/{station_id}/ws",
            get(hub_relay::handler),
        )
        .route("/api/v1/hub/range/command", post(hub_range::command))
        .route("/api/v1/ws", get(ws::handler))
        .route("/", get(web_assets::index))
        .route("/{*path}", get(web_assets::static_asset))
        // The permission check runs first, then the hub mode check, then
        // the check of the body.
        .route_layer(axum::middleware::from_fn(change_task))
        .route_layer(axum::middleware::from_fn(json_object_body))
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            hub_mode::guard,
        ))
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            access::check,
        ))
        .layer(axum::extract::DefaultBodyLimit::max(API_BODY_LIMIT))
        .layer(axum::middleware::map_response(refusals_as_json))
        .layer(axum::middleware::from_fn_with_state(guard, security::guard))
        .with_state(state)
}
