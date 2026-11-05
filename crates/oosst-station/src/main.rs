use anyhow::Context;
use axum::{
    body::Body,
    extract::{
        ws::{Message, WebSocket},
        Path, Query, State, WebSocketUpgrade,
    },
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use oosst_core::{score_shot, Target};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    net::TcpListener,
    sync::{broadcast, mpsc, oneshot},
    time::{self, MissedTickBehavior},
};

mod app_settings;
mod audio;
mod camera;
mod cli;
mod diagnostics;
mod history;
mod zero;

#[derive(RustEmbed)]
#[folder = "../../web/dist/"]
struct WebAssets;

#[derive(Clone)]
struct AppState {
    history: Option<Arc<history::HistoryStore>>,
    commands: mpsc::Sender<Command>,
    events: broadcast::Sender<ServerEvent>,
    camera_settings: Arc<camera::CameraSettingsStore>,
    app_settings: Arc<app_settings::AppSettingsStore>,
    audio: Arc<audio::AudioService>,
    stats: Arc<diagnostics::StationStats>,
}

/// Shots per series (matches the UI and `session_stats` default).
const SERIES_SIZE: usize = 10;

#[derive(Clone, Serialize)]
struct ServerEvent {
    #[serde(rename = "type")]
    kind: &'static str,
    ch: &'static str,
    seq: u64,
    t_us: i64,
    data: Value,
}

#[derive(Clone, Deserialize, Serialize)]
struct ShotView {
    #[serde(default)]
    episode_start_us: i64,
    t_us: i64,
    timing_approx: bool,
    number: usize,
    x_mm: f64,
    y_mm: f64,
    score_int: u8,
    score_tenths: u16,
    inner_ten: bool,
    /// Position from the nearest sample, not bracketing interpolation
    /// (docs/09 §7 `pos_approx`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pos_approx: bool,
}

#[derive(Clone, Deserialize, Serialize)]
struct Snapshot {
    session_id: Option<String>,
    status: String,
    title: String,
    target_id: String,
    input_mode: String,
    elapsed_us: i64,
    shots: Vec<ShotView>,
    /// Session zero offset Z added to simulated aims (docs/10 §4.6); camera
    /// sessions keep Z in the camera calibration instead.
    #[serde(default)]
    zero_x_mm: f64,
    #[serde(default)]
    zero_y_mm: f64,
    /// Audit log of shot placement corrections (FR-CAL-014).
    #[serde(default)]
    corrections: Vec<CorrectionRecord>,
}

/// One applied shot placement correction (FR-CAL-011/014 audit entry).
#[derive(Clone, Debug, Deserialize, Serialize)]
struct CorrectionRecord {
    shot_number: usize,
    scope: oosst_core::correction::CorrectionScope,
    dx_mm: f64,
    dy_mm: f64,
    /// Samples at or after this session time moved; `None` = whole session.
    from_us: Option<i64>,
    /// First repositioned shot.
    first_shot: usize,
    /// Session time when the correction was applied.
    applied_us: i64,
    applied_unix_ms: u128,
}

#[derive(Deserialize)]
struct CorrectShotRequest {
    x_mm: f64,
    y_mm: f64,
    #[serde(default)]
    scope: oosst_core::correction::CorrectionScope,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            session_id: None,
            status: "idle".to_owned(),
            title: String::new(),
            target_id: "issf_10m_air_pistol".to_owned(),
            input_mode: "simulator".to_owned(),
            elapsed_us: 0,
            shots: Vec::new(),
            zero_x_mm: 0.0,
            zero_y_mm: 0.0,
            corrections: Vec::new(),
        }
    }
}

enum Command {
    /// Explicit `trace.gap_break_ms` (µs) for live traces; `None` = auto.
    GapBreak(Option<i64>),
    TraceSettings {
        settings: oosst_core::trace::TraceSettings,
        reply: oneshot::Sender<Result<(), String>>,
    },
    TrackingLost,
    CameraAim {
        at: Instant,
        x_mm: f64,
        y_mm: f64,
    },
    AudioShot {
        at: Instant,
        aim: Result<camera::TriggerAim, String>,
        reply: oneshot::Sender<Result<(), String>>,
    },
    Snapshot(oneshot::Sender<Snapshot>),
    Diagnostics(oneshot::Sender<diagnostics::ActorDiagnostics>),
    NewSession {
        title: String,
        target_id: String,
        input_mode: String,
        reply: oneshot::Sender<Result<(), String>>,
    },
    Action {
        name: String,
        reply: oneshot::Sender<Result<(), String>>,
    },
    CameraShot {
        x_mm: f64,
        y_mm: f64,
        reply: oneshot::Sender<Result<(), String>>,
    },
    /// Move the last shot to (x, y) and apply the zero change to `scope`
    /// (FR-CAL-011, FR-CAL-014).
    CorrectShot {
        x_mm: f64,
        y_mm: f64,
        scope: oosst_core::correction::CorrectionScope,
        reply: oneshot::Sender<Result<oosst_core::correction::CorrectionPlan, String>>,
    },
    /// Manual zero change (FR-CAL-012) planned and applied by the actor
    /// (A5) through the correction path; see `zero.rs`.
    ChangeZero {
        zero_old: oosst_core::AimPosition,
        zero_new: oosst_core::AimPosition,
        scope: oosst_core::correction::CorrectionScope,
        reply: oneshot::Sender<Result<oosst_core::correction::CorrectionPlan, String>>,
    },
}

#[derive(Deserialize)]
struct NewSessionRequest {
    #[serde(default = "default_title")]
    title: String,
    #[serde(default = "default_target")]
    target_id: String,
    #[serde(default = "default_input_mode")]
    input_mode: String,
}

#[derive(Deserialize)]
struct ActionRequest {
    name: String,
}

#[derive(Deserialize)]
struct CameraControlRequest {
    value: Value,
}

#[derive(Deserialize)]
struct CameraSelectionRequest {
    device_id: String,
}

#[derive(Deserialize)]
struct ScaleLockRequest {
    target_id: String,
}

#[derive(Deserialize)]
struct ZeroCalibrationRequest {
    target_id: String,
    zero_x_mm: f64,
    zero_y_mm: f64,
}

#[derive(Deserialize)]
struct AnalysisQuery {
    #[serde(default = "default_control_ms")]
    control_ms: u32,
}
fn default_control_ms() -> u32 {
    oosst_core::metrics::default_control_ms()
}

/// Rejects control windows outside `metrics.control_time_ms` (schema range).
fn check_control_ms(control_ms: u32) -> Result<(), (StatusCode, String)> {
    oosst_core::metrics::MetricParams::default()
        .with_control_ms(control_ms)
        .map(|_| ())
        .map_err(|message| (StatusCode::BAD_REQUEST, message))
}

fn default_title() -> String {
    "Practice session".to_owned()
}

fn default_target() -> String {
    "issf_10m_air_pistol".to_owned()
}

fn default_input_mode() -> String {
    "simulator".to_owned()
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let defaults = oosst_core::settings::Settings::default();
    let options = match cli::parse(
        std::env::args_os().skip(1),
        std::env::var("OOSST_PORT").ok(),
        defaults.station.open_browser,
    ) {
        Ok(cli::Parsed::Run(options)) => options,
        Ok(cli::Parsed::Help) => {
            print!("{}", cli::HELP);
            return Ok(());
        }
        Err(message) => anyhow::bail!(message),
    };
    let (commands, command_rx) = mpsc::channel(128);
    let (events, _) = broadcast::channel(2048);
    let (history_store, history_writer) =
        history::HistoryStore::open(history::default_path()).map_err(anyhow::Error::msg)?;
    tokio::spawn(run_actor_with_history(
        command_rx,
        events.clone(),
        Some(history_writer),
    ));

    let camera_settings = Arc::new(camera::CameraSettingsStore::load());
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::TraceSettings {
            settings: camera_settings.snapshot().trace,
            reply,
        })
        .await
        .context("initializing trace settings")?;
    result
        .await
        .context("loading trace settings")?
        .map_err(anyhow::Error::msg)?;
    let app_settings = Arc::new(app_settings::AppSettingsStore::load());
    camera_settings.tracking.app.store(app_settings.current());
    commands
        .send(Command::GapBreak(gap_break_override(
            &app_settings.current(),
        )))
        .await
        .context("initializing trace gap")?;
    let state = AppState {
        history: Some(history_store),
        commands,
        events,
        camera_settings,
        app_settings,
        audio: Arc::new(audio::AudioService::new()),
        stats: Arc::new(diagnostics::StationStats::new()),
    };
    tokio::spawn(run_inputs(state.clone()));
    let app = Router::new()
        .route("/api/v1/info", get(info))
        .route("/api/v1/devices/audio", get(audio_devices))
        .route("/api/v1/audio", get(audio_status))
        .route("/api/v1/audio/start", post(audio_start))
        .route("/api/v1/audio/stop", post(audio_stop))
        .route("/api/v1/audio/threshold", put(audio_set_threshold))
        .route("/api/v1/audio/peak/reset", post(audio_reset_peak))
        .route("/api/v1/diagnostics", get(diagnostics::diagnostics))
        .route("/api/v1/settings", get(settings))
        .route("/api/v1/settings/schema", get(settings_schema))
        .route(
            "/api/v1/settings/app",
            get(app_settings_get).patch(app_settings_patch),
        )
        .route("/api/v1/settings/camera", put(select_camera))
        .route(
            "/api/v1/settings/trace",
            get(trace_settings).put(update_trace_settings),
        )
        .route("/api/v1/devices/cameras", get(cameras))
        .route("/api/v1/devices/cameras/{id}/modes", get(camera_modes))
        .route("/api/v1/devices/cameras/{id}/mode", put(camera_set_mode))
        .route("/api/v1/devices/cameras/{id}/preview", get(camera_preview))
        .route(
            "/api/v1/devices/cameras/{id}/performance",
            get(camera_performance),
        )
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
        .route("/api/v1/targets", get(targets))
        .route("/api/v1/targets/{id}", get(target))
        .route("/api/v1/session", get(session).post(new_session))
        .route("/api/v1/history/sessions", get(history_sessions))
        .route("/api/v1/history/sessions/{id}", get(history_session))
        .route(
            "/api/v1/history/sessions/{id}/metrics",
            get(history_metrics),
        )
        .route(
            "/api/v1/history/sessions/{id}/shots/{number}",
            get(history_shot),
        )
        .route("/api/v1/session/action", post(action))
        .route("/api/v1/session/camera-shot", post(camera_shot))
        .route("/api/v1/session/correct-shot", post(correct_shot))
        .route("/api/v1/session/zero", post(zero::change_zero))
        .route("/api/v1/ws", get(websocket))
        .route("/", get(index))
        .route("/{*path}", get(static_asset))
        .with_state(state);

    let mut bound = None;
    let mut last_error = None;
    for port in cli::candidate_ports(options.port, defaults.station.port) {
        match TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await {
            Ok(listener) => {
                bound = Some(listener);
                break;
            }
            Err(error) => {
                tracing::warn!(port, %error, "station port unavailable");
                last_error = Some(error);
            }
        }
    }
    let listener = match (bound, last_error) {
        (Some(listener), _) => listener,
        (None, Some(error)) => {
            return Err(error).context("binding OOSST to the local station port")
        }
        (None, None) => anyhow::bail!("no station port to bind"),
    };
    let address = listener.local_addr()?;
    println!("OOSST station ready at http://{address}");
    if options.open_browser {
        if let Err(error) = cli::open_browser(&format!("http://{address}/")) {
            tracing::warn!(%error, "could not open the browser; open the URL manually");
        }
    }
    axum::serve(listener, app).await.context("serving station")
}

async fn audio_devices() -> Result<Json<Value>, (StatusCode, String)> {
    tokio::task::spawn_blocking(audio::devices)
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map(Json)
        .map_err(|error| (StatusCode::SERVICE_UNAVAILABLE, error))
}

async fn audio_status(State(state): State<AppState>) -> Json<Value> {
    Json(state.audio.status())
}

async fn audio_start(
    State(state): State<AppState>,
    Json(config): Json<audio::AudioConfig>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let audio = Arc::clone(&state.audio);
    tokio::task::spawn_blocking(move || audio.start(config))
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    Ok(Json(state.audio.status()))
}

async fn audio_stop(State(state): State<AppState>) -> Result<Json<Value>, StatusCode> {
    let audio = Arc::clone(&state.audio);
    tokio::task::spawn_blocking(move || audio.stop())
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(state.audio.status()))
}

#[derive(Deserialize)]
struct ThresholdRequest {
    threshold_dbfs: f64,
}

/// Live threshold change of the running capture (FR-SHOT-013 calibration).
async fn audio_set_threshold(
    State(state): State<AppState>,
    Json(request): Json<ThresholdRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    if !state.audio.is_running() {
        return Err((
            StatusCode::CONFLICT,
            "Audio capture is not running".to_owned(),
        ));
    }
    state
        .audio
        .set_threshold(request.threshold_dbfs)
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    Ok(Json(state.audio.status()))
}

async fn audio_reset_peak(
    State(state): State<AppState>,
) -> Result<Json<Value>, (StatusCode, String)> {
    state
        .audio
        .reset_peak()
        .map_err(|error| (StatusCode::CONFLICT, error))?;
    Ok(Json(state.audio.status()))
}

async fn info() -> Json<Value> {
    Json(json!({"name":"OOSST", "version":env!("CARGO_PKG_VERSION"), "simulator":true}))
}

async fn cameras() -> Json<Value> {
    Json(serde_json::to_value(camera::enumerate()).unwrap_or(Value::Array(Vec::new())))
}

/// The JSON Schema of every setting (docs/14 §6, docs/17 §4.2).
async fn settings_schema() -> Json<Value> {
    Json(oosst_core::settings::Settings::schema())
}

/// `trace.gap_break_ms` as an explicit live-trace gap (µs), or `None` for auto.
fn gap_break_override(settings: &oosst_core::settings::Settings) -> Option<i64> {
    match settings.trace.gap_break_ms {
        oosst_core::settings::AutoOr::Value(ms) => Some(i64::from(ms) * 1000),
        oosst_core::settings::AutoOr::Auto => None,
    }
}

/// Effective station-wide settings plus any load problem (A10).
async fn app_settings_get(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "settings": *state.app_settings.current(),
        "load_error": state.app_settings.load_error(),
    }))
}

/// Validated RFC 7386 merge patch (docs/17 §4.2); invalid patches change
/// nothing and return every violation.
async fn app_settings_patch(
    State(state): State<AppState>,
    Json(patch): Json<Value>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let store = Arc::clone(&state.app_settings);
    let result = tokio::task::spawn_blocking(move || store.patch(&patch))
        .await
        .map_err(|error| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"errors": [error.to_string()]})),
            )
        })?;
    match result {
        Ok(settings) => {
            // Live settings reach the vision worker on its next frame.
            state
                .camera_settings
                .tracking
                .app
                .store(Arc::clone(&settings));
            let _ = state
                .commands
                .send(Command::GapBreak(gap_break_override(&settings)))
                .await;
            Ok(Json(json!({"settings": *settings})))
        }
        Err(error) => Err((StatusCode::BAD_REQUEST, Json(json!({"errors": error.0})))),
    }
}

async fn settings(State(state): State<AppState>) -> Json<Value> {
    Json(serde_json::to_value(state.camera_settings.snapshot()).unwrap_or(Value::Null))
}

async fn trace_settings(State(state): State<AppState>) -> Json<oosst_core::trace::TraceSettings> {
    Json(state.camera_settings.snapshot().trace)
}

async fn update_trace_settings(
    State(state): State<AppState>,
    Json(settings): Json<oosst_core::trace::TraceSettings>,
) -> Result<Json<oosst_core::trace::TraceSettings>, (StatusCode, String)> {
    state
        .camera_settings
        .save_trace_settings(settings)
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    let (reply, result) = oneshot::channel();
    state
        .commands
        .send(Command::TraceSettings { settings, reply })
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    result
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    Ok(Json(settings))
}

async fn select_camera(
    State(state): State<AppState>,
    Json(request): Json<CameraSelectionRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    camera::select_device(&state.camera_settings, &request.device_id)
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    Ok(Json(
        serde_json::to_value(state.camera_settings.snapshot()).unwrap_or(Value::Null),
    ))
}

async fn camera_modes(Path(id): Path<String>) -> Result<Json<Value>, (StatusCode, String)> {
    camera::modes(&id)
        .map(Json)
        .map_err(|error| (StatusCode::SERVICE_UNAVAILABLE, error))
}

async fn camera_set_mode(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(mode): Json<camera::CameraModeSetting>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let actual = camera::set_mode(&id, &mode, &state.camera_settings)
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    serde_json::to_value(actual)
        .map(Json)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))
}

async fn camera_controls(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, String)> {
    camera::controls(&id, &state.camera_settings)
        .and_then(|controls| serde_json::to_value(controls).map_err(|error| error.to_string()))
        .map(Json)
        .map_err(|error| (StatusCode::SERVICE_UNAVAILABLE, error))
}

async fn camera_set_control(
    State(state): State<AppState>,
    Path((id, control_id)): Path<(String, String)>,
    Json(request): Json<CameraControlRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    camera::set_control(&id, &control_id, &request.value, &state.camera_settings)
        .map(Json)
        .map_err(|error| (StatusCode::BAD_REQUEST, error))
}

async fn camera_performance(State(state): State<AppState>, Path(id): Path<String>) -> Json<Value> {
    Json(
        state
            .camera_settings
            .performance_for(&id)
            .unwrap_or(Value::Null),
    )
}

async fn camera_preview(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let (frames, mut receiver) = mpsc::channel::<Result<Vec<u8>, String>>(2);
    let settings = Arc::clone(&state.camera_settings);
    tokio::task::spawn_blocking(move || {
        if let Err(error) = camera::stream_preview(&id, &settings, frames.clone()) {
            tracing::warn!(camera = id, %error, "Camera pipeline failed");
            let _ = frames.try_send(Err(error));
        }
    });
    let stream = async_stream::stream! {
        while let Some(frame) = receiver.recv().await {
            match frame {
                Ok(frame) => {
                    let header = format!("--oosst-frame\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n", frame.len());
                    yield Ok::<bytes::Bytes, std::io::Error>(bytes::Bytes::from(header));
                    yield Ok(bytes::Bytes::from(frame));
                    yield Ok(bytes::Bytes::from_static(b"\r\n"));
                }
                Err(error) => {
                    yield Err(std::io::Error::other(error));
                    break;
                }
            }
        }
    };
    let mut response = Response::new(Body::from_stream(stream));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("multipart/x-mixed-replace; boundary=oosst-frame"),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn camera_detection(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let detection = camera::detect_target(&id, &state.camera_settings)
        .map_err(|error| (StatusCode::SERVICE_UNAVAILABLE, error))?;
    Ok(Json(match detection {
        Some(circle) => json!({
            "found": true,
            "center_x_px": circle.center_x_px,
            "center_y_px": circle.center_y_px,
            "radius_px": circle.radius_px,
            "confidence": circle.confidence,
        }),
        None => json!({"found": false}),
    }))
}

async fn camera_lock_scale(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<ScaleLockRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let target_json = target_data(&request.target_id)
        .ok_or_else(|| (StatusCode::BAD_REQUEST, "Unknown target id".to_owned()))?;
    let target: oosst_core::Target = serde_json::from_str(target_json)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    let calibration = camera::lock_scale(
        &id,
        &request.target_id,
        target.black.diameter_mm,
        &state.camera_settings,
    )
    .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    serde_json::to_value(calibration)
        .map(Json)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))
}

async fn camera_set_zero(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<ZeroCalibrationRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let calibration = camera::set_zero(
        &id,
        &request.target_id,
        request.zero_x_mm,
        request.zero_y_mm,
        &state.camera_settings,
    )
    .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    serde_json::to_value(calibration)
        .map(Json)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))
}

/// Shot placement correction (FR-CAL-011/014): moves the last shot to the
/// given position; the zero change applies to `scope` and future shots. For
/// camera sessions the camera calibration zero is updated as well.
async fn correct_shot(
    State(state): State<AppState>,
    Json(request): Json<CorrectShotRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let unavailable = || {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "Station is unavailable".to_owned(),
        )
    };
    let (reply, result) = oneshot::channel();
    state
        .commands
        .send(Command::CorrectShot {
            x_mm: request.x_mm,
            y_mm: request.y_mm,
            scope: request.scope,
            reply,
        })
        .await
        .map_err(|_| unavailable())?;
    let plan = result
        .await
        .map_err(|_| unavailable())?
        .map_err(|message| (StatusCode::CONFLICT, message))?;
    let current = session(State(state.clone()))
        .await
        .map_err(|status| (status, "Could not read session".to_owned()))?
        .0;
    let mut camera_zero = Value::Null;
    if current.input_mode == "camera" {
        // Z lives in the camera calibration: Z_new = Z_old + Δ (docs/10 §6.6).
        let settings = state.camera_settings.snapshot();
        if let Some(device) = settings.selected_device_id.as_deref() {
            if let Some(calibration) = settings
                .calibrations
                .get(&format!("{device}|{}", current.target_id))
            {
                let updated = camera::set_zero(
                    device,
                    &current.target_id,
                    calibration.zero_x_mm + plan.dx_mm,
                    calibration.zero_y_mm + plan.dy_mm,
                    &state.camera_settings,
                )
                .map_err(|error| (StatusCode::CONFLICT, error))?;
                camera_zero =
                    json!({"zero_x_mm": updated.zero_x_mm, "zero_y_mm": updated.zero_y_mm});
            }
        }
    }
    Ok(Json(
        json!({"correction": plan, "camera_zero": camera_zero, "session": current}),
    ))
}

async fn camera_shot(
    State(state): State<AppState>,
) -> Result<Json<Snapshot>, (StatusCode, String)> {
    let current = session(State(state.clone()))
        .await
        .map_err(|status| (status, "Could not read session".to_owned()))?
        .0;
    if current.status != "running" {
        return Err((
            StatusCode::CONFLICT,
            "Start a session before recording a camera shot".to_owned(),
        ));
    }
    if current.input_mode != "camera" {
        return Err((
            StatusCode::CONFLICT,
            "Choose Camera input when creating this session".to_owned(),
        ));
    }
    let camera_id = state
        .camera_settings
        .snapshot()
        .selected_device_id
        .ok_or_else(|| {
            (
                StatusCode::CONFLICT,
                "Select a camera in Settings first".to_owned(),
            )
        })?;
    let aim = camera::capture_aim(&camera_id, &current.target_id, &state.camera_settings)
        .map_err(|error| (StatusCode::CONFLICT, error))?;
    let (reply, result) = oneshot::channel();
    state
        .commands
        .send(Command::CameraShot {
            x_mm: aim.x_mm,
            y_mm: aim.y_mm,
            reply,
        })
        .await
        .map_err(|_| {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "Station is unavailable".to_owned(),
            )
        })?;
    result
        .await
        .map_err(|_| {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "Station is unavailable".to_owned(),
            )
        })?
        .map_err(|message| (StatusCode::CONFLICT, message))?;
    session(State(state))
        .await
        .map_err(|status| (status, "Could not read session".to_owned()))
}

async fn targets() -> Json<Value> {
    Json(json!([
        {"id":"issf_10m_air_pistol", "name":"10 m Air Pistol"},
        {"id":"issf_10m_air_rifle", "name":"10 m Air Rifle"},
        {"id":"issf_25m_precision_pistol", "name":"25 m Precision Pistol"},
        {"id":"issf_25m_rapid_fire_pistol", "name":"25 m Rapid Fire Pistol"},
        {"id":"issf_50m_rifle", "name":"50 m Rifle"}
    ]))
}

async fn target(Path(id): Path<String>) -> Result<Json<Value>, StatusCode> {
    let source = match id.as_str() {
        "issf_10m_air_pistol" => {
            include_str!("../../../oosst-spec/data/targets/issf_10m_air_pistol.json")
        }
        "issf_10m_air_rifle" => {
            include_str!("../../../oosst-spec/data/targets/issf_10m_air_rifle.json")
        }
        "issf_25m_precision_pistol" => {
            include_str!("../../../oosst-spec/data/targets/issf_25m_precision_pistol.json")
        }
        "issf_25m_rapid_fire_pistol" => {
            include_str!("../../../oosst-spec/data/targets/issf_25m_rapid_fire_pistol.json")
        }
        "issf_50m_rifle" => include_str!("../../../oosst-spec/data/targets/issf_50m_rifle.json"),
        _ => return Err(StatusCode::NOT_FOUND),
    };
    serde_json::from_str(source)
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn history_sessions(
    State(state): State<AppState>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let store = state.history.ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "History unavailable".to_owned(),
    ))?;
    tokio::task::spawn_blocking(move || store.sessions())
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map(Json)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn history_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let store = state.history.ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "History unavailable".to_owned(),
    ))?;
    tokio::task::spawn_blocking(move || store.session(&id))
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?
        .map(Json)
        .ok_or((StatusCode::NOT_FOUND, "Session not found".to_owned()))
}

async fn history_shot(
    State(state): State<AppState>,
    Path((id, number)): Path<(String, usize)>,
    Query(query): Query<AnalysisQuery>,
) -> Result<Json<Value>, (StatusCode, String)> {
    check_control_ms(query.control_ms)?;
    let store = state.history.ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "History unavailable".to_owned(),
    ))?;
    tokio::task::spawn_blocking(move || store.shot_with_control(&id, number, query.control_ms))
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?
        .map(Json)
        .ok_or((StatusCode::NOT_FOUND, "Shot not found".to_owned()))
}

async fn history_metrics(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<AnalysisQuery>,
) -> Result<Json<Value>, (StatusCode, String)> {
    check_control_ms(query.control_ms)?;
    let store = state.history.ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "History unavailable".into(),
    ))?;
    tokio::task::spawn_blocking(move || store.session_metrics(&id, query.control_ms))
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?
        .map(Json)
        .ok_or((StatusCode::NOT_FOUND, "Session not found".into()))
}

async fn session(State(state): State<AppState>) -> Result<Json<Snapshot>, StatusCode> {
    let (reply, result) = oneshot::channel();
    state
        .commands
        .send(Command::Snapshot(reply))
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    result
        .await
        .map(Json)
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)
}

async fn new_session(
    State(state): State<AppState>,
    Json(request): Json<NewSessionRequest>,
) -> Result<Json<Snapshot>, (StatusCode, String)> {
    if target_data(&request.target_id).is_none() {
        return Err((StatusCode::BAD_REQUEST, "Unknown target id".to_owned()));
    }
    match request.input_mode.as_str() {
        "simulator" => {}
        "camera" => {
            let settings = state.camera_settings.snapshot();
            let camera_id = settings.selected_device_id.ok_or_else(|| {
                (
                    StatusCode::CONFLICT,
                    "Select a camera in Settings first".to_owned(),
                )
            })?;
            if !settings
                .calibrations
                .contains_key(&format!("{camera_id}|{}", request.target_id))
            {
                return Err((
                    StatusCode::CONFLICT,
                    "Lock the camera scale for this target in Settings first".to_owned(),
                ));
            }
        }
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                "Input mode must be simulator or camera".to_owned(),
            ))
        }
    }
    let (reply, result) = oneshot::channel();
    state
        .commands
        .send(Command::NewSession {
            title: request.title,
            target_id: request.target_id,
            input_mode: request.input_mode,
            reply,
        })
        .await
        .map_err(|_| {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "Station is unavailable".to_owned(),
            )
        })?;
    result
        .await
        .map_err(|_| {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "Station is unavailable".to_owned(),
            )
        })?
        .map_err(|message| (StatusCode::CONFLICT, message))?;
    session(State(state))
        .await
        .map_err(|status| (status, "Could not read session".to_owned()))
}

async fn action(
    State(state): State<AppState>,
    Json(request): Json<ActionRequest>,
) -> Result<Json<Snapshot>, (StatusCode, String)> {
    let (reply, result) = oneshot::channel();
    state
        .commands
        .send(Command::Action {
            name: request.name,
            reply,
        })
        .await
        .map_err(|_| {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "Station is unavailable".to_owned(),
            )
        })?;
    result
        .await
        .map_err(|_| {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "Station is unavailable".to_owned(),
            )
        })?
        .map_err(|message| (StatusCode::CONFLICT, message))?;
    session(State(state))
        .await
        .map_err(|status| (status, "Could not read session".to_owned()))
}

async fn websocket(State(state): State<AppState>, upgrade: WebSocketUpgrade) -> impl IntoResponse {
    upgrade.on_upgrade(move |socket| stream_events(socket, state))
}

async fn stream_events(mut socket: WebSocket, state: AppState) {
    let _client = state.stats.client();
    let mut receiver = state.events.subscribe();
    let (reply, result) = oneshot::channel();
    if state.commands.send(Command::Snapshot(reply)).await.is_ok() {
        if let Ok(snapshot) = result.await {
            let welcome = json!({"type":"state", "ch":"state", "seq":0, "t_us":snapshot.elapsed_us, "data":snapshot});
            if socket
                .send(Message::Text(welcome.to_string().into()))
                .await
                .is_err()
            {
                return;
            }
        }
    }
    let trace_settings =
        json!({"type":"trace_settings","ch":"state","data":state.camera_settings.snapshot().trace});
    if socket
        .send(Message::Text(trace_settings.to_string().into()))
        .await
        .is_err()
    {
        return;
    }
    loop {
        tokio::select! {
            event = receiver.recv() => match event {
                Ok(event) => {
                    if socket.send(Message::Text(serde_json::to_string(&event).unwrap_or_default().into())).await.is_err() { break; }
                    state.stats.event_sent();
                }
                Err(broadcast::error::RecvError::Lagged(count)) => {
                    state.stats.lagged(count);
                    let gap = json!({"type":"gap", "ch":"aim", "data":{"dropped":count}});
                    if socket.send(Message::Text(gap.to_string().into())).await.is_err() { break; }
                }
                Err(broadcast::error::RecvError::Closed) => break,
            },
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Close(_))) | None => break,
                Some(Ok(Message::Ping(payload))) => {
                    if socket.send(Message::Pong(payload)).await.is_err() { break; }
                }
                Some(Err(_)) => break,
                _ => {}
            }
        }
    }
}

async fn index() -> Response {
    asset_response("index.html")
}

async fn static_asset(Path(path): Path<String>) -> Response {
    asset_response(&path)
}

fn asset_response(path: &str) -> Response {
    let path = if path.is_empty() { "index.html" } else { path };
    let content = WebAssets::get(path).or_else(|| WebAssets::get("index.html"));
    match content {
        Some(file) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            let mut response = Response::new(Body::from(file.data));
            *response.status_mut() = StatusCode::OK;
            response.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_str(mime.as_ref())
                    .unwrap_or(HeaderValue::from_static("application/octet-stream")),
            );
            response
        }
        None => (
            StatusCode::NOT_FOUND,
            "Web app assets are missing. Run `npm --prefix web run build`.",
        )
            .into_response(),
    }
}

fn target_data(id: &str) -> Option<&'static str> {
    match id {
        "issf_10m_air_pistol" => Some(include_str!(
            "../../../oosst-spec/data/targets/issf_10m_air_pistol.json"
        )),
        "issf_10m_air_rifle" => Some(include_str!(
            "../../../oosst-spec/data/targets/issf_10m_air_rifle.json"
        )),
        "issf_25m_precision_pistol" => Some(include_str!(
            "../../../oosst-spec/data/targets/issf_25m_precision_pistol.json"
        )),
        "issf_25m_rapid_fire_pistol" => Some(include_str!(
            "../../../oosst-spec/data/targets/issf_25m_rapid_fire_pistol.json"
        )),
        "issf_50m_rifle" => Some(include_str!(
            "../../../oosst-spec/data/targets/issf_50m_rifle.json"
        )),
        _ => None,
    }
}

struct Actor {
    recording: bool,
    recorded_points: Vec<history::RecordedPoint>,
    trace_settings: oosst_core::trace::TraceSettings,
    trace_gate: oosst_core::trace::LiveTrace,
    gap_break_us: Option<i64>,
    camera_state_tick: u32,
    accept_audio_after: Option<Instant>,
    snapshot: Snapshot,
    target: Option<Target>,
    session_started: Option<Instant>,
    paused_at: Option<Instant>,
    paused_total: Duration,
    aim_seq: u64,
    shot_seq: u64,
    state_seq: u64,
    simulator_ticks: u64,
    /// Session time of the last simulator step; automatic shots planned in
    /// `(simulator_last_us, now]` fire at their planned time (FR-SIM-001).
    simulator_last_us: i64,
    /// Planned automatic shots the trace gate refused (A10).
    simulator_skipped_shots: u64,
    /// Corrections of samples already handed to the history writer, applied
    /// with the next commit (FR-CAL-014).
    pending_shifts: Vec<history::SampleShift>,
    events: broadcast::Sender<ServerEvent>,
}

async fn run_inputs(state: AppState) {
    let mut ticker = time::interval(Duration::from_millis(20));
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut pending = Vec::<audio::SoundCandidate>::new();
    let mut trigger_seq = 0_u64;
    let mut last_camera_sequence = None;
    let mut camera_visible = false;
    let mut retry_at = Instant::now();
    loop {
        ticker.tick().await;
        let (reply, result) = oneshot::channel();
        if state.commands.send(Command::Snapshot(reply)).await.is_err() {
            break;
        }
        let Ok(snapshot) = result.await else { break };
        let selected = state.camera_settings.snapshot().selected_device_id;
        let active = snapshot.status == "running" && snapshot.input_mode == "camera";
        // The session target selects the calibration that locks the
        // tracker's expected radius (docs/08 §3, §6.1).
        let tracking_target = active.then(|| snapshot.target_id.clone());
        if state.camera_settings.tracking.target_id.load().as_deref() != tracking_target.as_ref() {
            state
                .camera_settings
                .tracking
                .target_id
                .store(tracking_target.map(Arc::new));
        }
        if active {
            if let Some(id) = selected.as_ref() {
                state.camera_settings.stop_other_session_captures(id);
                let running = state
                    .camera_settings
                    .performance_for(id)
                    .is_some_and(|stats| stats["running"] == true);
                if running || Instant::now() >= retry_at {
                    let settings = Arc::clone(&state.camera_settings);
                    let camera_id = id.clone();
                    let started = tokio::task::spawn_blocking(move || {
                        camera::ensure_session_capture(camera_id, settings)
                    })
                    .await;
                    if let Ok(Err(error)) = started {
                        retry_at = Instant::now() + Duration::from_secs(1);
                        state
                            .audio
                            .record_event(json!({"accepted":false,"reason":error}));
                    }
                }
                // Forward every valid sample since the last poll, in order
                // and at its own time (A6). Short detection dropouts become
                // small time gaps that the trace bridges; tracking is lost
                // only after no valid sample for `trace.gap_break_ms`.
                let aims = state.camera_settings.live_aims_since(
                    id,
                    &snapshot.target_id,
                    last_camera_sequence,
                );
                last_camera_sequence = aims.latest_seq;
                if !aims.samples.is_empty() {
                    camera_visible = true;
                }
                for (_, at, aim) in aims.samples {
                    let _ = state
                        .commands
                        .send(Command::CameraAim {
                            at,
                            x_mm: aim.x_mm,
                            y_mm: aim.y_mm,
                        })
                        .await;
                }
                let lost = aims
                    .last_valid_at
                    .is_none_or(|at| at.elapsed() > aims.gap_break);
                if camera_visible && lost {
                    camera_visible = false;
                    let _ = state.commands.send(Command::TrackingLost).await;
                }
            }
        } else {
            state.camera_settings.stop_session_capture();
            last_camera_sequence = None;
            camera_visible = false;
        }
        while let Some(candidate) = state.audio.pop_candidate() {
            pending.push(candidate);
        }
        let mut remaining = Vec::new();
        for candidate in pending.drain(..) {
            let aim = if !candidate.is_active() {
                Err("Audio capture stopped or changed before decision".to_owned())
            } else if active {
                selected
                    .as_ref()
                    .ok_or_else(|| "No camera selected".to_owned())
                    .and_then(|id| {
                        state
                            .camera_settings
                            .aim_at(id, &snapshot.target_id, candidate.at)
                    })
            } else {
                Err("No running camera session".to_owned())
            };
            if active
                && aim
                    .as_ref()
                    .is_err_and(|error| error.contains("Waiting for camera samples"))
                && Instant::now() < candidate.at + Duration::from_millis(75)
            {
                remaining.push(candidate);
                continue;
            }
            let (reply, result) = oneshot::channel();
            if state
                .commands
                .send(Command::AudioShot {
                    at: candidate.at,
                    aim,
                    reply,
                })
                .await
                .is_err()
            {
                return;
            }
            let decision = match result.await {
                Ok(Ok(())) => {
                    json!({"accepted":true,"reason":"shot recorded","level_dbfs":candidate.level_dbfs})
                }
                Ok(Err(error)) => {
                    json!({"accepted":false,"reason":error,"level_dbfs":candidate.level_dbfs})
                }
                Err(_) => return,
            };
            state.audio.record_event(decision.clone());
            // Every trigger decision reaches the clients, so a rejected shot
            // and its reason are visible in the live view (A10).
            trigger_seq += 1;
            let _ = state.events.send(ServerEvent {
                kind: "trigger",
                ch: "audio",
                seq: trigger_seq,
                t_us: snapshot.elapsed_us,
                data: decision,
            });
        }
        pending = remaining;
    }
}

#[cfg(test)]
async fn run_actor(commands: mpsc::Receiver<Command>, events: broadcast::Sender<ServerEvent>) {
    run_actor_with_history(commands, events, None).await;
}

async fn commit_history(
    actor: &mut Actor,
    writer: Option<&history::HistoryWriter>,
    saved: &mut Snapshot,
) -> Result<(), String> {
    if let Some(writer) = writer {
        let points = std::mem::take(&mut actor.recorded_points);
        let shifts = std::mem::take(&mut actor.pending_shifts);
        if let Err(error) = writer
            .save_with_shifts(actor.snapshot.clone(), points.clone(), shifts.clone())
            .await
        {
            actor.recorded_points = points;
            actor.pending_shifts = shifts;
            actor.snapshot = saved.clone();
            if actor.snapshot.status == "running" || actor.snapshot.status == "paused" {
                actor.snapshot.status = "paused".to_owned();
                actor.paused_at = Some(Instant::now());
            } else {
                actor.session_started = None;
            }
            return Err(format!("History write failed; session stopped: {error}"));
        }
        *saved = actor.snapshot.clone();
    }
    Ok(())
}

async fn run_actor_with_history(
    mut commands: mpsc::Receiver<Command>,
    events: broadcast::Sender<ServerEvent>,
    writer: Option<history::HistoryWriter>,
) {
    let (pending_events, mut pending) = broadcast::channel(2048);
    let mut actor = Actor::new(pending_events);
    actor.recording = writer.is_some();
    let mut saved = actor.snapshot.clone();
    let mut last_flush = Instant::now();
    let mut events_broadcast = 0_u64;
    let mut internal_lagged = 0_u64;
    let mut ticker = time::interval(Duration::from_millis(33));
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            command = commands.recv() => match command {
                Some(Command::GapBreak(gap_break_us)) => {
                    actor.gap_break_us = gap_break_us;
                    actor.trace_gate.set_gap_break_us(gap_break_us);
                }
                Some(Command::TraceSettings {settings,reply}) => {
                    actor.refresh_elapsed(); actor.trace_gate.advance(actor.snapshot.elapsed_us);
                    let result = actor.trace_gate.set_settings(settings);
                    if result.is_ok() {
                        actor.trace_settings = settings; actor.state_seq += 1;
                        let _ = actor.events.send(ServerEvent {kind:"trace_settings",ch:"state",seq:actor.state_seq,
                            t_us:actor.snapshot.elapsed_us,data:json!(settings)});
                    }
                    let _ = reply.send(result);
                }
                Some(Command::TrackingLost) => {
                    actor.refresh_elapsed(); actor.trace_gate.observe_absence(actor.snapshot.elapsed_us);
                    let _ = actor.events.send(ServerEvent {kind:"tracking_lost",ch:"aim",seq:actor.aim_seq,
                        t_us:actor.snapshot.elapsed_us,data:json!({})});
                }
                Some(Command::CameraAim { at,x_mm,y_mm }) => {
                    if actor.snapshot.status == "running" && actor.snapshot.input_mode == "camera" {
                        actor.refresh_elapsed(); actor.aim_seq += 1;
                        let t_us = actor.session_started.and_then(|started| at.checked_duration_since(started))
                            .unwrap_or_default().saturating_sub(actor.paused_total).as_micros() as i64;
                        actor.trace_gate.push(x_mm,y_mm,t_us,actor.aim_seq);
                        actor.record_trace_point();
                        let _ = actor.events.send(ServerEvent { kind:"aim", ch:"aim", seq:actor.aim_seq,
                            t_us, data:json!({"x_mm":x_mm,"y_mm":y_mm}) });
                    }
                }
                Some(Command::AudioShot { at,aim,reply }) => {
                    let mut result = actor.record_audio_shot(at,aim);
                    if result.is_ok() { result = commit_history(&mut actor,writer.as_ref(),&mut saved).await; }
                    if result.is_err() { while pending.try_recv().is_ok() {} actor.publish_state(); }
                    let _ = reply.send(result);
                }
                Some(Command::Snapshot(reply)) => { actor.refresh_elapsed(); let _ = reply.send(actor.snapshot.clone()); }
                Some(Command::Diagnostics(reply)) => {
                    actor.refresh_elapsed();
                    let _ = reply.send(actor.diagnostics(events_broadcast, internal_lagged));
                }
                Some(Command::NewSession { title, target_id, input_mode, reply }) => {
                    let mut result = commit_history(&mut actor,writer.as_ref(),&mut saved).await;
                    if result.is_ok() { result = actor.new_session(title, target_id, input_mode); }
                    if result.is_ok() { result = commit_history(&mut actor,writer.as_ref(),&mut saved).await; }
                    let _ = reply.send(result);
                    actor.publish_state();
                }
                Some(Command::Action { name, reply }) => {
                    let mut result = actor.action(&name);
                    if result.is_ok() { result = commit_history(&mut actor,writer.as_ref(),&mut saved).await; }
                    if result.is_err() { while pending.try_recv().is_ok() {} }
                    let _ = reply.send(result);
                    actor.publish_state();
                }
                Some(Command::CorrectShot { x_mm, y_mm, scope, reply }) => {
                    let mut result = actor.correct_last_shot(x_mm, y_mm, scope);
                    if result.is_ok() {
                        if let Err(error) = commit_history(&mut actor, writer.as_ref(), &mut saved).await {
                            result = Err(error);
                        }
                    }
                    let _ = reply.send(result);
                    actor.publish_state();
                }
                Some(Command::ChangeZero { zero_old, zero_new, scope, reply }) => {
                    let mut result = actor.change_zero(zero_old, zero_new, scope);
                    if result.is_ok() {
                        if let Err(error) = commit_history(&mut actor, writer.as_ref(), &mut saved).await {
                            result = Err(error);
                        }
                    }
                    let _ = reply.send(result);
                    actor.publish_state();
                }
                Some(Command::CameraShot { x_mm, y_mm, reply }) => {
                    let mut result = actor.record_camera_shot(x_mm, y_mm);
                    if result.is_ok() { result = commit_history(&mut actor,writer.as_ref(),&mut saved).await; }
                    if result.is_err() { while pending.try_recv().is_ok() {} }
                    let _ = reply.send(result);
                    actor.publish_state();
                }
                None => { let _ = commit_history(&mut actor,writer.as_ref(),&mut saved).await; break; },
            },
            _ = ticker.tick() => actor.tick(),
        }
        let mut outgoing = Vec::new();
        loop {
            match pending.try_recv() {
                Ok(event) => outgoing.push(event),
                // A10: count staging-queue overruns instead of skipping them.
                Err(broadcast::error::TryRecvError::Lagged(count)) => internal_lagged += count,
                Err(_) => break,
            }
        }
        if (outgoing.iter().any(|event| event.kind == "shot")
            && actor.snapshot.shots.len() != saved.shots.len())
            || last_flush.elapsed() >= Duration::from_secs(1)
        {
            match commit_history(&mut actor, writer.as_ref(), &mut saved).await {
                Ok(()) => last_flush = Instant::now(),
                Err(error) => {
                    outgoing.retain(|event| event.kind != "shot");
                    outgoing.retain(|event| event.kind != "state");
                    let _ = events.send(ServerEvent {
                        kind: "error",
                        ch: "state",
                        seq: actor.state_seq,
                        t_us: actor.snapshot.elapsed_us,
                        data: json!({"message":error}),
                    });
                    actor.publish_state();
                }
            }
        }
        for event in outgoing {
            events_broadcast += 1;
            let _ = events.send(event);
        }
    }
}

impl Actor {
    fn diagnostics(
        &self,
        events_broadcast: u64,
        internal_lagged_events: u64,
    ) -> diagnostics::ActorDiagnostics {
        diagnostics::ActorDiagnostics {
            session_id: self.snapshot.session_id.clone(),
            status: self.snapshot.status.clone(),
            input_mode: self.snapshot.input_mode.clone(),
            elapsed_us: self.snapshot.elapsed_us,
            shots: self.snapshot.shots.len(),
            trace_points_pending: self.recorded_points.len(),
            recording: self.recording,
            aim_events: self.aim_seq,
            shot_events: self.shot_seq,
            state_events: self.state_seq,
            events_broadcast,
            internal_lagged_events,
        }
    }

    fn new(events: broadcast::Sender<ServerEvent>) -> Self {
        Self {
            recording: false,
            recorded_points: Vec::new(),
            trace_settings: oosst_core::trace::TraceSettings::default(),
            trace_gate: oosst_core::trace::LiveTrace::default(),
            gap_break_us: None,
            camera_state_tick: 0,
            accept_audio_after: None,
            snapshot: Snapshot::default(),
            target: None,
            session_started: None,
            paused_at: None,
            paused_total: Duration::ZERO,
            aim_seq: 0,
            shot_seq: 0,
            state_seq: 0,
            simulator_ticks: 0,
            simulator_last_us: 0,
            simulator_skipped_shots: 0,
            pending_shifts: Vec::new(),
            events,
        }
    }

    fn new_session(
        &mut self,
        title: String,
        target_id: String,
        input_mode: String,
    ) -> Result<(), String> {
        if self.snapshot.status == "running" || self.snapshot.status == "paused" {
            return Err("End the active session before creating another".to_owned());
        }
        if input_mode != "simulator" && input_mode != "camera" {
            return Err("Input mode must be simulator or camera".to_owned());
        }
        let json = target_data(&target_id).ok_or_else(|| "Unknown target id".to_owned())?;
        self.target = Some(serde_json::from_str(json).map_err(|error| error.to_string())?);
        self.trace_gate = oosst_core::trace::LiveTrace::default();
        self.trace_gate.set_gap_break_us(self.gap_break_us);
        self.trace_gate.set_settings(self.trace_settings)?;
        if let Some(target) = self.target.as_ref() {
            self.trace_gate.configure_target(target);
        }
        self.snapshot = Snapshot {
            session_id: Some(uuid::Uuid::now_v7().to_string()),
            status: "created".to_owned(),
            title,
            target_id,
            input_mode,
            elapsed_us: 0,
            shots: Vec::new(),
            ..Snapshot::default()
        };
        self.pending_shifts.clear();
        self.session_started = None;
        self.accept_audio_after = None;
        self.paused_at = None;
        self.paused_total = Duration::ZERO;
        self.aim_seq = 0;
        self.shot_seq = 0;
        self.simulator_ticks = 0;
        self.simulator_last_us = 0;
        self.simulator_skipped_shots = 0;
        self.recorded_points.clear();
        Ok(())
    }

    fn action(&mut self, name: &str) -> Result<(), String> {
        match name {
            "session.start" if self.snapshot.status == "created" => {
                self.snapshot.status = "running".to_owned();
                self.session_started = Some(Instant::now());
                self.accept_audio_after = self.session_started;
                self.paused_total = Duration::ZERO;
                Ok(())
            }
            "session.pause" if self.snapshot.status == "running" => {
                self.paused_at = Some(Instant::now());
                self.refresh_elapsed();
                self.snapshot.status = "paused".to_owned();
                self.trace_gate.end_episode();
                Ok(())
            }
            "session.resume" if self.snapshot.status == "paused" => {
                if let Some(paused_at) = self.paused_at.take() {
                    self.paused_total += paused_at.elapsed();
                }
                self.snapshot.status = "running".to_owned();
                self.accept_audio_after = Some(Instant::now());
                Ok(())
            }
            "session.end"
                if self.snapshot.status == "running" || self.snapshot.status == "paused" =>
            {
                self.refresh_elapsed();
                self.snapshot.status = "ended".to_owned();
                self.trace_gate.end_episode();
                self.paused_at = None;
                Ok(())
            }
            "sim.shot"
                if self.snapshot.status == "running" && self.snapshot.input_mode == "simulator" =>
            {
                self.refresh_elapsed();
                self.add_shot()
            }
            "sim.shot" => {
                Err("Start a simulator session before firing a simulated shot".to_owned())
            }
            _ => Err(format!(
                "Action {name} is not valid while the session is {}",
                self.snapshot.status
            )),
        }
    }

    fn tick(&mut self) {
        if self.snapshot.status != "running" {
            return;
        }
        self.refresh_elapsed();
        self.trace_gate.advance(self.snapshot.elapsed_us);
        if self.snapshot.input_mode == "camera" {
            self.camera_state_tick += 1;
            if self.camera_state_tick.is_multiple_of(30) {
                self.publish_state();
            }
            return;
        }
        self.simulator_step();
    }

    /// One simulator step at `snapshot.elapsed_us`: fires the automatic shot
    /// planned for this interval at its exact planned time, then publishes
    /// the current aim (FR-SIM-001).
    fn simulator_step(&mut self) {
        let now_us = self.snapshot.elapsed_us;
        self.simulator_ticks += 1;
        let due = oosst_core::simulator_shot_due(self.simulator_last_us, now_us);
        if let Some(shot_us) = due {
            if let Some(aim) = self.publish_simulator_aim_at(shot_us) {
                // The gate refuses when a manual shot already used this
                // trace or the re-arm time exceeds the simulated exit.
                if let Err(reason) = self.add_shot_at_time(aim.x_mm, aim.y_mm, shot_us) {
                    self.simulator_skipped_shots += 1;
                    tracing::debug!(
                        shot_us,
                        skipped = self.simulator_skipped_shots,
                        reason,
                        "simulated automatic shot skipped"
                    );
                }
            }
        }
        if due != Some(now_us) {
            self.publish_simulator_aim();
        }
        self.simulator_last_us = self.simulator_last_us.max(now_us);
        if self.simulator_ticks.is_multiple_of(30) {
            self.publish_state();
        }
    }

    fn publish_simulator_aim(&mut self) -> Option<oosst_core::AimPosition> {
        self.publish_simulator_aim_at(self.snapshot.elapsed_us)
    }

    fn publish_simulator_aim_at(&mut self, t_us: i64) -> Option<oosst_core::AimPosition> {
        let target = self.target.as_ref()?;
        let motion = oosst_core::simulator_aim(target, t_us);
        let aim = oosst_core::AimPosition {
            x_mm: motion.x_mm + self.snapshot.zero_x_mm,
            y_mm: motion.y_mm + self.snapshot.zero_y_mm,
        };
        self.aim_seq += 1;
        self.trace_gate.push(aim.x_mm, aim.y_mm, t_us, self.aim_seq);
        self.record_trace_point();
        let sample = json!({
            "x_mm": aim.x_mm,
            "y_mm": aim.y_mm,
        });
        let _ = self.events.send(ServerEvent {
            kind: "aim",
            ch: "aim",
            seq: self.aim_seq,
            t_us,
            data: sample,
        });
        Some(aim)
    }

    fn record_trace_point(&mut self) {
        if !self.recording {
            return;
        }
        if let (Some(point), Some(episode_start_us)) = (
            self.trace_gate.latest_point(),
            self.trace_gate.episode_start_us(),
        ) {
            if point.seq == self.aim_seq
                && self
                    .recorded_points
                    .last()
                    .is_none_or(|last| last.point.seq != point.seq)
            {
                self.recorded_points.push(history::RecordedPoint {
                    episode_start_us,
                    point,
                });
            }
        }
    }

    fn add_shot(&mut self) -> Result<(), String> {
        // Automatic shots planned before a manual shot never fire after it.
        self.simulator_last_us = self.simulator_last_us.max(self.snapshot.elapsed_us);
        if let Some(aim) = self.publish_simulator_aim() {
            self.add_shot_at(aim.x_mm, aim.y_mm)
        } else {
            Err("No simulator target selected".to_owned())
        }
    }

    fn record_camera_shot(&mut self, x_mm: f64, y_mm: f64) -> Result<(), String> {
        if self.snapshot.status != "running" {
            return Err("Start a session before recording a camera shot".to_owned());
        }
        self.refresh_elapsed();
        self.add_shot_at(x_mm, y_mm)
    }

    fn record_audio_shot(
        &mut self,
        at: Instant,
        aim: Result<camera::TriggerAim, String>,
    ) -> Result<(), String> {
        if self.snapshot.status != "running" || self.snapshot.input_mode != "camera" {
            return Err("No running camera session".to_owned());
        }
        let started = self.session_started.ok_or("Session clock is unavailable")?;
        let accepting_since = self
            .accept_audio_after
            .ok_or("Session audio gate is unavailable")?;
        if at < accepting_since + Duration::from_millis(300) {
            return Err("Need 300 ms tracking after start or resume".to_owned());
        }
        if at < started {
            return Err("Audio trigger predates this session".to_owned());
        }
        let trigger = aim?;
        let t_us = at
            .duration_since(started)
            .saturating_sub(self.paused_total)
            .as_micros() as i64;
        self.add_shot_at_time(trigger.aim.x_mm, trigger.aim.y_mm, t_us)?;
        if let Some(shot) = self.snapshot.shots.last_mut() {
            shot.pos_approx = trigger.pos_approx;
        }
        Ok(())
    }

    fn add_shot_at(&mut self, x_mm: f64, y_mm: f64) -> Result<(), String> {
        self.add_shot_at_time(x_mm, y_mm, self.snapshot.elapsed_us)
    }

    fn add_shot_at_time(&mut self, x_mm: f64, y_mm: f64, t_us: i64) -> Result<(), String> {
        if self.trace_gate.is_empty() {
            self.aim_seq += 1;
            self.trace_gate.push(x_mm, y_mm, t_us, self.aim_seq);
            self.record_trace_point();
            let _ = self.events.send(ServerEvent {
                kind: "aim",
                ch: "aim",
                seq: self.aim_seq,
                t_us,
                data: json!({"x_mm":x_mm,"y_mm":y_mm}),
            });
        }
        if !self.trace_gate.can_shoot_at(t_us) {
            return Err("Move aim outside the target and return before the next shot".to_owned());
        }
        let target = self
            .target
            .as_ref()
            .ok_or_else(|| "No target is selected".to_owned())?;
        let score = score_shot(target, x_mm, y_mm, target.default_projectile_diameter_mm)
            .map_err(|error| format!("Could not score shot: {error:?}"))?;
        let number = self.snapshot.shots.len() + 1;
        self.trace_gate.shot(t_us);
        let shot = ShotView {
            episode_start_us: self.trace_gate.episode_start_us().unwrap_or(t_us),
            t_us,
            timing_approx: self.snapshot.input_mode == "camera",
            number,
            x_mm,
            y_mm,
            score_int: score.score_int,
            score_tenths: score.score_tenths,
            inner_ten: score.inner_ten,
            pos_approx: false,
        };
        self.snapshot.shots.push(shot.clone());
        self.shot_seq += 1;
        let _ = self.events.send(ServerEvent {
            kind: "shot",
            ch: "shot",
            seq: self.shot_seq,
            t_us,
            data: serde_json::to_value(shot).unwrap_or(Value::Null),
        });
        self.publish_state();
        Ok(())
    }

    /// Moves the last shot to the clicked position and applies the zero
    /// change Δ to the shots and samples in `scope` and to all future
    /// simulated aims (FR-CAL-011, FR-CAL-014, docs/10 §6.6–6.7).
    fn correct_last_shot(
        &mut self,
        x_mm: f64,
        y_mm: f64,
        scope: oosst_core::correction::CorrectionScope,
    ) -> Result<oosst_core::correction::CorrectionPlan, String> {
        use oosst_core::correction::{plan_last_shot_correction, rescore, CorrectionShot};
        if self.snapshot.session_id.is_none() {
            return Err("No session is active".to_owned());
        }
        let target = self
            .target
            .as_ref()
            .ok_or_else(|| "No target is selected".to_owned())?;
        let shots: Vec<_> = self
            .snapshot
            .shots
            .iter()
            .map(|shot| CorrectionShot {
                number: shot.number,
                episode_start_us: shot.episode_start_us,
                x_mm: shot.x_mm,
                y_mm: shot.y_mm,
            })
            .collect();
        let plan = plan_last_shot_correction(
            target,
            oosst_core::AimPosition {
                x_mm: self.snapshot.zero_x_mm,
                y_mm: self.snapshot.zero_y_mm,
            },
            &shots,
            oosst_core::AimPosition { x_mm, y_mm },
            scope,
            SERIES_SIZE,
        )
        .map_err(|error| match error {
            oosst_core::correction::CorrectionError::NoShot => "No shot to correct".to_owned(),
            other => format!("Invalid correction: {other:?}"),
        })?;
        let mut moved = Vec::new();
        for shot in self
            .snapshot
            .shots
            .iter_mut()
            .filter(|shot| plan.moves_shot(shot.number))
        {
            let position = plan.apply(oosst_core::AimPosition {
                x_mm: shot.x_mm,
                y_mm: shot.y_mm,
            });
            let score = rescore(target, position)
                .map_err(|error| format!("Could not score corrected shot: {error:?}"))?;
            moved.push((shot.number, position, score));
        }
        for (number, position, score) in moved {
            if let Some(shot) = self
                .snapshot
                .shots
                .iter_mut()
                .find(|shot| shot.number == number)
            {
                shot.x_mm = position.x_mm;
                shot.y_mm = position.y_mm;
                shot.score_int = score.score_int;
                shot.score_tenths = score.score_tenths;
                shot.inner_ten = score.inner_ten;
            }
        }
        self.trace_gate
            .translate_from(plan.dx_mm, plan.dy_mm, plan.from_us);
        for recorded in &mut self.recorded_points {
            if plan.moves_sample(recorded.point.t_us) {
                recorded.point.x_mm += plan.dx_mm;
                recorded.point.y_mm += plan.dy_mm;
            }
        }
        self.pending_shifts.push(history::SampleShift {
            from_us: plan.from_us,
            dx_mm: plan.dx_mm,
            dy_mm: plan.dy_mm,
        });
        if self.snapshot.input_mode != "camera" {
            self.snapshot.zero_x_mm = plan.zero_x_mm;
            self.snapshot.zero_y_mm = plan.zero_y_mm;
        }
        self.snapshot.corrections.push(CorrectionRecord {
            shot_number: plan.shot_number,
            scope: plan.scope,
            dx_mm: plan.dx_mm,
            dy_mm: plan.dy_mm,
            from_us: plan.from_us,
            first_shot: plan.first_shot,
            applied_us: self.snapshot.elapsed_us,
            applied_unix_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_millis()),
        });
        self.shot_seq += 1;
        let _ = self.events.send(ServerEvent {
            kind: "correction",
            ch: "shot",
            seq: self.shot_seq,
            t_us: self.snapshot.elapsed_us,
            data: serde_json::to_value(plan).unwrap_or(Value::Null),
        });
        Ok(plan)
    }

    fn refresh_elapsed(&mut self) {
        if let Some(started) = self.session_started {
            let paused =
                self.paused_total + self.paused_at.map_or(Duration::ZERO, |at| at.elapsed());
            self.snapshot.elapsed_us = started.elapsed().saturating_sub(paused).as_micros() as i64;
        }
    }

    fn publish_state(&mut self) {
        self.state_seq += 1;
        let _ = self.events.send(ServerEvent {
            kind: "state",
            ch: "state",
            seq: self.state_seq,
            t_us: self.snapshot.elapsed_us,
            data: serde_json::to_value(&self.snapshot).unwrap_or(Value::Null),
        });
    }
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn fr_data_002_published_shots_are_already_committed_with_trace() {
        let path =
            std::env::temp_dir().join(format!("oosst-actor-history-{}.db", uuid::Uuid::now_v7()));
        let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
        let (commands, receiver) = mpsc::channel(16);
        let (events, mut subscriber) = broadcast::channel(64);
        let actor = tokio::spawn(run_actor_with_history(receiver, events, Some(writer)));
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::NewSession {
                title: "Committed shot".into(),
                target_id: default_target(),
                input_mode: "simulator".into(),
                reply,
            })
            .await
            .expect("new session");
        result.await.expect("reply").expect("created");
        for name in ["session.start", "sim.shot"] {
            let (reply, result) = oneshot::channel();
            commands
                .send(Command::Action {
                    name: name.into(),
                    reply,
                })
                .await
                .expect("action");
            result.await.expect("reply").expect("accepted");
        }
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::Snapshot(reply))
            .await
            .expect("snapshot");
        let snapshot = result.await.expect("snapshot reply");
        let shot_event = time::timeout(Duration::from_secs(1), async {
            loop {
                let event = subscriber.recv().await.expect("event");
                if event.kind == "shot" {
                    break event;
                }
            }
        })
        .await
        .expect("shot published");
        let recorded = store
            .shot(snapshot.session_id.as_deref().expect("ID"), 1)
            .expect("read")
            .expect("committed before publish");
        assert_eq!(
            recorded["shot"]["score_tenths"],
            shot_event.data["score_tenths"]
        );
        assert!(!recorded["points"].as_array().expect("trace").is_empty());
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::Action {
                name: "session.end".into(),
                reply,
            })
            .await
            .expect("end");
        result.await.expect("reply").expect("ended");
        drop(commands);
        actor.await.expect("actor stops");
        drop(store);
        std::fs::remove_file(path).expect("cleanup");
    }

    #[tokio::test]
    async fn fr_data_002_storage_failure_pauses_without_publishing_uncommitted_shot() {
        let (commands, receiver) = mpsc::channel(16);
        let (events, mut subscriber) = broadcast::channel(64);
        let actor = tokio::spawn(run_actor_with_history(
            receiver,
            events,
            Some(history::HistoryWriter::reject_shot_writes()),
        ));
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::NewSession {
                title: "Failure test".into(),
                target_id: default_target(),
                input_mode: "simulator".into(),
                reply,
            })
            .await
            .expect("new");
        result.await.expect("reply").expect("session");
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::Action {
                name: "session.start".into(),
                reply,
            })
            .await
            .expect("start");
        result.await.expect("reply").expect("started");
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::Action {
                name: "sim.shot".into(),
                reply,
            })
            .await
            .expect("shot");
        assert!(result
            .await
            .expect("reply")
            .expect_err("failed write")
            .contains("History write failed"));
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::Snapshot(reply))
            .await
            .expect("snapshot");
        let snapshot = result.await.expect("reply");
        assert_eq!(snapshot.status, "paused");
        assert!(snapshot.shots.is_empty());
        while let Ok(event) = subscriber.try_recv() {
            assert_ne!(event.kind, "shot");
        }
        drop(commands);
        actor.await.expect("actor stops");
    }

    #[test]
    fn fr_shot_004_trace_must_leave_and_return_before_another_shot() {
        let (events, _) = broadcast::channel(32);
        let mut actor = Actor::new(events);
        actor.trace_settings = oosst_core::trace::TraceSettings {
            outside_hold_ms: 2000,
        };
        actor
            .new_session("rearm".into(), default_target(), "camera".into())
            .expect("session");
        actor.action("session.start").expect("start");
        actor.add_shot_at_time(0.0, 0.0, 0).expect("first shot");
        actor.trace_gate.advance(2_000_000);
        assert!(actor.add_shot_at_time(0.0, 0.0, 2_000_000).is_err());
        actor.trace_gate.push(1000.0, 0.0, 2_100_000, 2);
        assert!(actor.add_shot_at_time(1000.0, 0.0, 2_100_000).is_err());
        actor.trace_gate.push(0.0, 0.0, 3_600_000, 3);
        assert!(actor.add_shot_at_time(0.0, 0.0, 3_600_000).is_err());
        actor.trace_gate.push(1000.0, 0.0, 3_700_000, 4);
        actor.trace_gate.push(0.0, 0.0, 5_700_000, 5);
        actor
            .add_shot_at_time(0.0, 0.0, 5_700_000)
            .expect("rearmed shot");
        assert_eq!(actor.snapshot.shots.len(), 2);
    }

    #[tokio::test]
    async fn fr_live_002_trace_settings_are_validated_and_broadcast() {
        let (commands, receiver) = mpsc::channel(8);
        let (events, mut subscriber) = broadcast::channel(16);
        let actor = tokio::spawn(run_actor(receiver, events));
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::TraceSettings {
                settings: oosst_core::trace::TraceSettings {
                    outside_hold_ms: 2000,
                },
                reply,
            })
            .await
            .expect("settings command");
        result.await.expect("reply").expect("settings accepted");
        let event = subscriber.recv().await.expect("settings event");
        assert_eq!(event.kind, "trace_settings");
        assert_eq!(event.data["outside_hold_ms"], 2000);
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::TraceSettings {
                settings: oosst_core::trace::TraceSettings { outside_hold_ms: 0 },
                reply,
            })
            .await
            .expect("invalid settings command");
        assert!(result.await.expect("reply").is_err());
        assert!(subscriber.try_recv().is_err());
        drop(commands);
        actor.await.expect("actor stops");
    }

    #[tokio::test]
    async fn fr_shot_001_threshold_candidate_scores_bracketed_camera_aim() {
        let (commands, receiver) = mpsc::channel(128);
        let (events, _) = broadcast::channel(128);
        let actor = tokio::spawn(run_actor(receiver, events.clone()));
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::NewSession {
                title: "Threshold integration".to_owned(),
                target_id: "issf_10m_air_pistol".to_owned(),
                input_mode: "camera".to_owned(),
                reply,
            })
            .await
            .expect("session command");
        result.await.expect("reply").expect("session");
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::Action {
                name: "session.start".to_owned(),
                reply,
            })
            .await
            .expect("start command");
        result.await.expect("reply").expect("start");
        time::sleep(Duration::from_millis(350)).await;
        let at = Instant::now();
        let audio = Arc::new(audio::AudioService::new());
        audio.inject_threshold_sample(0.2, at);
        let state = AppState {
            history: None,
            commands: commands.clone(),
            events,
            camera_settings: Arc::new(camera::CameraSettingsStore::with_audio_test_history(at)),
            app_settings: Arc::new(app_settings::AppSettingsStore::load_from(
                std::env::temp_dir().join(format!("oosst-test-{}.json", uuid::Uuid::now_v7())),
            )),
            audio: audio.clone(),
            stats: Arc::new(diagnostics::StationStats::new()),
        };
        let inputs = tokio::spawn(run_inputs(state));
        let snapshot = time::timeout(Duration::from_secs(1), async {
            loop {
                let (reply, result) = oneshot::channel();
                commands
                    .send(Command::Snapshot(reply))
                    .await
                    .expect("snapshot command");
                let snapshot = result.await.expect("snapshot");
                if !snapshot.shots.is_empty() {
                    break snapshot;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("automatic threshold shot");
        assert_eq!(snapshot.shots.len(), 1);
        assert!((snapshot.shots[0].x_mm + 0.5).abs() < 0.001);
        assert_eq!(snapshot.shots[0].score_int, 10);
        assert!(snapshot.shots[0].t_us >= 300_000);
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::Action {
                name: "session.pause".to_owned(),
                reply,
            })
            .await
            .expect("pause command");
        result.await.expect("reply").expect("pause");
        audio.inject_threshold_sample(0.2, Instant::now());
        time::timeout(Duration::from_secs(1), async {
            while audio.status()["last_event"]["accepted"] != false {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("paused trigger rejected");
        inputs.abort();
        actor.abort();
        audio.stop();
    }

    #[test]
    fn fr_shot_001_audio_shots_require_running_camera_session_and_valid_aim() {
        let (events, _) = broadcast::channel(16);
        let mut actor = Actor::new(events);
        actor
            .new_session(
                "Audio test".to_owned(),
                "issf_10m_air_pistol".to_owned(),
                "camera".to_owned(),
            )
            .expect("session");
        assert!(actor
            .record_audio_shot(
                Instant::now(),
                Ok(camera::TriggerAim {
                    aim: oosst_core::AimPosition {
                        x_mm: 1.0,
                        y_mm: 2.0
                    },
                    pos_approx: false,
                })
            )
            .is_err());
        actor.action("session.start").expect("start");
        let started = Instant::now() - Duration::from_secs(1);
        actor.session_started = Some(started);
        actor.accept_audio_after = Some(started);
        actor
            .record_audio_shot(
                started + Duration::from_millis(500),
                Ok(camera::TriggerAim {
                    aim: oosst_core::AimPosition {
                        x_mm: 1.0,
                        y_mm: 2.0,
                    },
                    pos_approx: false,
                }),
            )
            .expect("shot");
        assert_eq!(actor.snapshot.shots[0].t_us, 500_000);
        assert_eq!(actor.snapshot.shots[0].x_mm, 1.0);
        assert!(actor
            .record_audio_shot(Instant::now(), Err("not aiming".to_owned()))
            .is_err());
        actor.action("session.pause").expect("pause");
        assert!(actor
            .record_audio_shot(
                Instant::now(),
                Ok(camera::TriggerAim {
                    aim: oosst_core::AimPosition {
                        x_mm: 1.0,
                        y_mm: 2.0
                    },
                    pos_approx: false,
                })
            )
            .is_err());
        actor.action("session.resume").expect("resume");
        assert!(actor
            .record_audio_shot(
                started + Duration::from_millis(500),
                Ok(camera::TriggerAim {
                    aim: oosst_core::AimPosition {
                        x_mm: 1.0,
                        y_mm: 2.0
                    },
                    pos_approx: false,
                })
            )
            .is_err());
        assert_eq!(actor.snapshot.shots.len(), 1);
    }
    use super::*;

    #[tokio::test]
    async fn fr_sim_001_session_requires_explicit_start_and_scores_simulated_shot() {
        let (commands, command_rx) = mpsc::channel(16);
        let (events, _) = broadcast::channel(16);
        tokio::spawn(run_actor(command_rx, events));
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::NewSession {
                title: "test".into(),
                target_id: default_target(),
                input_mode: "simulator".to_owned(),
                reply,
            })
            .await
            .expect("actor accepts new session");
        assert!(result.await.expect("new session result").is_ok());
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::Action {
                name: "sim.shot".into(),
                reply,
            })
            .await
            .expect("actor accepts command");
        assert!(result.await.expect("action result").is_err());
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::Action {
                name: "session.start".into(),
                reply,
            })
            .await
            .expect("actor accepts command");
        assert!(result.await.expect("action result").is_ok());
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::Action {
                name: "sim.shot".into(),
                reply,
            })
            .await
            .expect("actor accepts command");
        assert!(result.await.expect("action result").is_ok());
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::Snapshot(reply))
            .await
            .expect("actor accepts snapshot request");
        let snapshot = result.await.expect("snapshot response");
        assert_eq!(snapshot.shots.len(), 1);
        assert_eq!(snapshot.status, "running");
        assert!((0..=109).contains(&snapshot.shots[0].score_tenths));
    }

    /// A running simulator session on a session clock the test controls.
    fn simulator_actor(target_id: &str) -> (Actor, broadcast::Receiver<ServerEvent>) {
        let (events, receiver) = broadcast::channel(4096);
        let mut actor = Actor::new(events);
        actor
            .new_session("simulated".into(), target_id.into(), "simulator".into())
            .expect("session");
        actor.action("session.start").expect("start");
        actor.session_started = None;
        (actor, receiver)
    }

    /// Steps the simulator at the 30 Hz actor tick up to `until_us`.
    fn run_simulator(actor: &mut Actor, until_us: i64) {
        let mut now_us = actor.simulator_last_us;
        while now_us < until_us {
            now_us = (now_us + 33_333).min(until_us);
            actor.snapshot.elapsed_us = now_us;
            actor.trace_gate.advance(now_us);
            actor.simulator_step();
        }
    }

    #[test]
    fn fr_sim_001_manual_and_automatic_shots_match_trace_at_shot_time() {
        for target_id in ["issf_10m_air_pistol", "issf_10m_air_rifle"] {
            for automatic in [false, true] {
                let (mut actor, mut receiver) = simulator_actor(target_id);
                let planned = oosst_core::simulator_cycle(0).shot_us;
                let expected_t = if automatic {
                    actor.simulator_last_us = planned - 20_000;
                    actor.snapshot.elapsed_us = planned + 13_333;
                    actor.simulator_step();
                    planned
                } else {
                    actor.snapshot.elapsed_us = planned - 300_000;
                    actor.action("sim.shot").expect("manual shot");
                    planned - 300_000
                };
                assert_eq!(actor.snapshot.shots.len(), 1);
                let shot = &actor.snapshot.shots[0];
                assert_eq!(shot.t_us, expected_t);
                let target = actor.target.as_ref().expect("target");
                let expected = oosst_core::simulator_aim(target, shot.t_us);
                assert_eq!((shot.x_mm, shot.y_mm), (expected.x_mm, expected.y_mm));
                let mut trace = None;
                let mut aims = Vec::new();
                while let Ok(event) = receiver.try_recv() {
                    if event.kind == "aim" {
                        aims.push(event.t_us);
                        trace = Some(event);
                    } else if event.kind == "shot" {
                        let point = trace.as_ref().expect("trace precedes shot");
                        assert_eq!(point.t_us, event.t_us);
                        assert_eq!(point.data["x_mm"], event.data["x_mm"]);
                        assert_eq!(point.data["y_mm"], event.data["y_mm"]);
                    }
                }
                // Automatic: the shot-time sample, then the tick's own sample.
                let expected_aims = if automatic {
                    vec![planned, planned + 13_333]
                } else {
                    vec![expected_t]
                };
                assert_eq!(aims, expected_aims);
                let expected_score = score_shot(
                    target,
                    expected.x_mm,
                    expected.y_mm,
                    target.default_projectile_diameter_mm,
                )
                .expect("score");
                assert_eq!(shot.score_tenths, expected_score.score_tenths);
            }
        }
    }

    #[test]
    fn fr_sim_001_automatic_shots_fire_in_the_hold_of_every_cycle() {
        for target_id in [
            "issf_10m_air_pistol",
            "issf_10m_air_rifle",
            "issf_50m_rifle",
        ] {
            let (mut actor, _receiver) = simulator_actor(target_id);
            let cycles = 6;
            run_simulator(&mut actor, oosst_core::simulator_cycle(cycles - 1).end_us);
            assert_eq!(actor.simulator_skipped_shots, 0, "{target_id}");
            assert_eq!(actor.snapshot.shots.len(), cycles as usize, "{target_id}");
            let target = actor.target.as_ref().expect("target");
            for (index, shot) in actor.snapshot.shots.iter().enumerate() {
                let cycle = oosst_core::simulator_cycle(index as u64);
                assert_eq!(shot.t_us, cycle.shot_us);
                assert!(cycle.hold_start_us < shot.t_us && shot.t_us < cycle.lift_start_us);
                let aim = oosst_core::simulator_aim(target, shot.t_us);
                assert_eq!((shot.x_mm, shot.y_mm), (aim.x_mm, aim.y_mm));
                assert!(shot.score_int >= 6, "{target_id}: {}", shot.score_tenths);
            }
        }
    }

    #[test]
    fn fr_sim_001_manual_shots_do_not_advance_automatic_shot_cadence() {
        let (mut actor, _receiver) = simulator_actor("issf_10m_air_pistol");
        let first = oosst_core::simulator_cycle(0);
        run_simulator(&mut actor, first.hold_start_us + 200_000);
        actor.action("sim.shot").expect("manual shot in the hold");
        // The planned shot of the same trace is refused by the re-arm gate
        // and skipped; later cycles keep their planned times.
        run_simulator(&mut actor, oosst_core::simulator_cycle(2).end_us);
        let times: Vec<_> = actor.snapshot.shots.iter().map(|shot| shot.t_us).collect();
        assert_eq!(
            times,
            vec![
                first.hold_start_us + 200_000,
                oosst_core::simulator_cycle(1).shot_us,
                oosst_core::simulator_cycle(2).shot_us,
            ]
        );
        assert_eq!(actor.simulator_skipped_shots, 1);
        // A manual shot while the aim is parked off the canvas is refused
        // and does not disturb the cadence either.
        run_simulator(
            &mut actor,
            oosst_core::simulator_cycle(3).start_us + 100_000,
        );
        assert!(actor.action("sim.shot").is_err());
        run_simulator(&mut actor, oosst_core::simulator_cycle(3).end_us);
        assert_eq!(
            actor.snapshot.shots.last().map(|shot| shot.t_us),
            Some(oosst_core::simulator_cycle(3).shot_us)
        );
    }

    #[test]
    fn fr_sim_001_long_rearm_skips_automatic_shots_without_errors() {
        let (events, _receiver) = broadcast::channel(4096);
        let mut actor = Actor::new(events);
        actor.trace_settings = oosst_core::trace::TraceSettings {
            outside_hold_ms: 10_000,
        };
        actor
            .new_session("long rearm".into(), default_target(), "simulator".into())
            .expect("session");
        actor.action("session.start").expect("start");
        actor.session_started = None;
        run_simulator(&mut actor, oosst_core::simulator_cycle(3).end_us);
        assert_eq!(actor.snapshot.shots.len(), 1);
        assert_eq!(actor.simulator_skipped_shots, 3);
        assert_eq!(actor.snapshot.status, "running");
    }

    #[test]
    fn fr_live_001_camera_coordinate_is_scored_and_stored() {
        let (events, _) = broadcast::channel(16);
        let mut actor = Actor::new(events);
        actor
            .new_session(
                "camera shot test".into(),
                default_target(),
                "camera".to_owned(),
            )
            .expect("built-in target loads");
        assert!(actor.record_camera_shot(8.0, 0.0).is_err());
        actor.action("session.start").expect("session starts");
        actor
            .record_camera_shot(8.0, 0.0)
            .expect("camera position is recorded");

        let shot = &actor.snapshot.shots[0];
        assert_eq!((shot.x_mm, shot.y_mm), (8.0, 0.0));
        assert_eq!(shot.score_int, 10);
        assert_eq!(shot.score_tenths, 100);
    }

    #[test]
    fn fr_cal_011_correction_moves_shots_in_scope_rescores_and_shifts_future_aim() {
        use oosst_core::correction::CorrectionScope;
        let (events, mut received) = broadcast::channel(64);
        let mut actor = Actor::new(events);
        actor
            .new_session("correction".into(), default_target(), "simulator".into())
            .expect("session");
        assert!(actor
            .correct_last_shot(0.0, 0.0, CorrectionScope::FromShot)
            .is_err());
        actor.snapshot.shots = (1..=3)
            .map(|number| ShotView {
                episode_start_us: (number as i64 - 1) * 10_000_000,
                t_us: (number as i64 - 1) * 10_000_000 + 4_000_000,
                timing_approx: false,
                number,
                x_mm: 3.0,
                y_mm: -1.0,
                score_int: 10,
                score_tenths: 105,
                inner_ten: true,
                pos_approx: false,
            })
            .collect();
        actor.recorded_points = [5_000_000, 15_000_000, 25_000_000]
            .into_iter()
            .enumerate()
            .map(|(index, t_us)| history::RecordedPoint {
                episode_start_us: t_us - 5_000_000,
                point: oosst_core::trace::TracePoint {
                    x_mm: 3.0,
                    y_mm: -1.0,
                    t_us,
                    seq: index as u64 + 1,
                    break_before: index == 0,
                },
            })
            .collect();
        actor.trace_gate.push(3.0, -1.0, 24_000_000, 1);
        // AT-CAL-05 geometry: last shot (3, −1) → (0, 0), Δ = (−3, +1).
        let plan = actor
            .correct_last_shot(0.0, 0.0, CorrectionScope::FromShot)
            .expect("corrected");
        assert_eq!((plan.dx_mm, plan.dy_mm), (-3.0, 1.0));
        let shots = &actor.snapshot.shots;
        assert_eq!((shots[2].x_mm, shots[2].y_mm), (0.0, 0.0));
        assert_eq!(shots[2].score_tenths, 109);
        assert_eq!((shots[1].x_mm, shots[1].score_tenths), (3.0, 105));
        let moved: Vec<_> = actor
            .recorded_points
            .iter()
            .map(|recorded| recorded.point.x_mm)
            .collect();
        assert_eq!(moved, [3.0, 3.0, 0.0]);
        assert_eq!(actor.trace_gate.points()[0].x_mm, 0.0);
        assert_eq!(actor.pending_shifts.len(), 1);
        assert_eq!(actor.snapshot.corrections[0].first_shot, 3);
        // The new zero applies to every later simulated aim.
        assert_eq!(
            (actor.snapshot.zero_x_mm, actor.snapshot.zero_y_mm),
            (-3.0, 1.0)
        );
        let motion = oosst_core::simulator_aim(actor.target.as_ref().expect("target"), 30_000_000);
        let aim = actor.publish_simulator_aim_at(30_000_000).expect("aim");
        assert_eq!((aim.x_mm, aim.y_mm), (motion.x_mm - 3.0, motion.y_mm + 1.0));
        let mut kinds = Vec::new();
        while let Ok(event) = received.try_recv() {
            kinds.push(event.kind);
        }
        assert!(kinds.contains(&"correction"));
        // Whole session: every shot moves by the new Δ.
        let plan = actor
            .correct_last_shot(1.0, 0.0, CorrectionScope::Session)
            .expect("session correction");
        assert_eq!(plan.from_us, None);
        let xs: Vec<_> = actor.snapshot.shots.iter().map(|shot| shot.x_mm).collect();
        assert_eq!(xs, [4.0, 4.0, 1.0]);
        assert_eq!(actor.snapshot.zero_x_mm, -2.0);
        assert_eq!(actor.snapshot.corrections.len(), 2);
        assert!(actor
            .correct_last_shot(f64::NAN, 0.0, CorrectionScope::Session)
            .is_err());
    }

    #[test]
    fn fr_ses_001_camera_session_does_not_inject_simulated_aim_or_shots() {
        let (events, _) = broadcast::channel(16);
        let mut actor = Actor::new(events);
        actor
            .new_session(
                "camera mode test".into(),
                default_target(),
                "camera".to_owned(),
            )
            .expect("camera session created");
        actor.action("session.start").expect("session starts");
        actor.tick();
        assert!(actor.action("sim.shot").is_err());
        assert!(actor.snapshot.shots.is_empty());
        assert_eq!(actor.snapshot.input_mode, "camera");
    }
}
