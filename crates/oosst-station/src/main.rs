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
mod presets;
mod session_actor;
mod session_api;

pub(crate) use session_actor::{Command, ShotView, Snapshot};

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

#[derive(Clone, Serialize)]
struct ServerEvent {
    #[serde(rename = "type")]
    kind: &'static str,
    ch: &'static str,
    seq: u64,
    t_us: i64,
    data: Value,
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
    tokio::spawn(session_actor::run_actor_with_history(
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
    commands
        .send(Command::AppSettings(app_settings.current()))
        .await
        .context("initializing session settings")?;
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
        .route(
            "/api/v1/session",
            get(session_api::session).post(session_api::new_session),
        )
        .route("/api/v1/presets", get(session_api::presets_list))
        .route("/api/v1/presets/{id}", get(session_api::preset))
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
        .route("/api/v1/session/action", post(session_api::action))
        .route(
            "/api/v1/session/camera-shot",
            post(session_api::camera_shot),
        )
        .route(
            "/api/v1/session/correct-shot",
            post(session_api::correct_shot),
        )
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
            let _ = state
                .commands
                .send(Command::AppSettings(Arc::clone(&settings)))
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
mod tests {
    use super::*;
    use session_actor::{run_actor, NewSessionSpec};

    #[tokio::test]
    async fn fr_shot_001_threshold_candidate_scores_bracketed_camera_aim() {
        let (commands, receiver) = mpsc::channel(128);
        let (events, _) = broadcast::channel(128);
        let actor = tokio::spawn(run_actor(receiver, events.clone()));
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::NewSession {
                spec: NewSessionSpec {
                    title: "Threshold integration".to_owned(),
                    target_id: "issf_10m_air_pistol".to_owned(),
                    input_mode: "camera".to_owned(),
                    preset_id: None,
                    projectile_mm: None,
                },
                reply,
            })
            .await
            .expect("session command");
        // Free training starts on creation (preset `start: auto`).
        result.await.expect("reply").expect("session");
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
                args: Value::Null,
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
}
