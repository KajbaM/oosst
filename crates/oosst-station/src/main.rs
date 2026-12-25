use anyhow::Context;
use axum::{
    body::Body,
    extract::{ConnectInfo, Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Extension, Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    sync::{broadcast, mpsc, oneshot},
    time::{self, MissedTickBehavior},
};

mod about_api;
mod access;
mod app_settings;
mod archive_api;
mod audio;
mod calibration_api;
mod calibration_sync;
mod camera;
mod camera_opener;
mod cli;
mod connections;
mod data_api;
mod dataset_io;
mod device_link;
mod device_watch;
mod diagnostics;
mod disciplines;
mod equipment_api;
mod headless;
mod history;
mod hole_watch;
mod hub;
mod hub_client;
mod hub_collect;
mod hub_discovery;
mod hub_identity;
mod hub_mode;
mod hub_pairing;
mod hub_range;
mod hub_relay;
mod hub_stations_api;
mod library_lock;
mod locations;
mod log_file;
mod logging;
mod mdns;
mod network;
mod network_api;
mod notes_api;
mod paired_clients;
mod pairing;
mod pairing_api;
mod perf;
mod permissions;
mod presets;
mod presets_api;
mod protocol;
mod ranges_api;
mod readiness_api;
mod recording;
mod security;
mod sensors;
mod session_actor;
mod session_api;
mod sessions_api;
mod settings_transfer;
mod shooters_api;
mod shot_decision;
mod sim;
mod sources;
mod station_platform;
mod stop_request;
mod stored_file;
mod target_registry;
mod targets_api;
mod thread_priority;
mod tray;
mod web_assets;
#[cfg(windows)]
mod windows_device_tree;
mod wizard_api;
mod wizard_device;
mod write_timing;
mod ws;
mod zero;

pub(crate) use session_actor::{Command, ShotView, Snapshot};

#[derive(Clone)]
struct AppState {
    history: Option<Arc<history::HistoryStore>>,
    commands: mpsc::Sender<Command>,
    events: broadcast::Sender<ServerEvent>,
    camera_settings: Arc<camera::CameraSettingsStore>,
    app_settings: Arc<app_settings::AppSettingsStore>,
    audio: Arc<audio::AudioService>,
    /// The external sensors (FR-SEN-001).
    sensors: Arc<sensors::Sensors>,
    stats: Arc<diagnostics::StationStats>,
    /// Live stream hub fed by `events` (FR-NET-002, `ws`).
    hub: hub::Hub,
    /// Open pairings and the attempt limits (FR-NET-003).
    pairing: Arc<pairing::Pairing>,
    /// The network values of the start and the mDNS state (FR-NET-004).
    network: Arc<network_api::NetworkState>,
    /// Station or hub (FR-HUB-001): the hub refuses the session and
    /// device commands and routes.
    mode: hub_mode::StationMode,
    /// The station list of the hub (FR-HUB-002). `None` in station mode:
    /// a station starts no hub task (NFR-SEC-002).
    stations: Option<Arc<hub_discovery::Discovery>>,
}

#[derive(Clone, Serialize)]
struct ServerEvent {
    #[serde(rename = "type")]
    kind: &'static str,
    ch: &'static str,
    seq: u64,
    t_us: i64,
    data: Value,
    /// The roles that receive the message (docs/17 §3.5). The hub sends a
    /// `withheld` message in its place to each other connection.
    #[serde(skip_serializing)]
    audience: access::Class,
    /// The JSON text of the data when the producer wrote it once: the
    /// `state` message (FR-NET-011, design D2 of `state-bounded-lists`).
    /// `data` is then `Null`, and a clone of the event clones a pointer.
    #[serde(skip_serializing)]
    text: Option<Arc<str>>,
    /// A binary frame of a sensor channel (docs/17 §3.5.4). The hub writes
    /// its sequence number into it. `data` is then `Null`.
    #[serde(skip_serializing)]
    frame: Option<Arc<[u8]>>,
    /// The `session_id` of the data of a `state` text, for the clock reset
    /// of the hub (FR-MOD-004). `None` for an event with `data`.
    #[serde(skip_serializing)]
    session_id: Option<Value>,
}

impl ServerEvent {
    /// The data as a `Value`: `data`, or the parsed `text` (tests).
    #[cfg(test)]
    fn value(&self) -> Value {
        self.text.as_deref().map_or_else(
            || self.data.clone(),
            |text| serde_json::from_str(text).unwrap_or(Value::Null),
        )
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CameraControlRequest {
    value: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CameraSelectionRequest {
    device_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScaleLockRequest {
    target_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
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

/// Sets the Windows timer resolution of this process to 1 ms. The default
/// of 15.6 ms makes every short timed wait (a 1 ms park, a tokio timer) last
/// up to 15.6 ms, which delays the shot decision and the sample forwarding
/// (A4, NFR-LAT-004). Windows 10 2004 and newer apply it to this process
/// only.
#[cfg(windows)]
fn raise_timer_resolution() {
    // SAFETY: `timeBeginPeriod` takes a plain integer and has no
    // preconditions; the station never calls `timeEndPeriod`, the setting
    // ends with the process.
    let result = unsafe { windows_sys::Win32::Media::timeBeginPeriod(1) };
    if result != 0 {
        tracing::warn!(result, "Could not set the 1 ms timer resolution");
    }
}

/// Worker threads of the async runtime: a fixed number, not one for each
/// processor core (NFR-PERF-009, docs/15 ADR-020).
const RUNTIME_WORKERS: usize = 4;

/// The longest wait at the end for device calls that still run.
const RUNTIME_END: Duration = Duration::from_secs(2);

fn main() -> anyhow::Result<()> {
    // The drop at the end writes the last lines to the log files.
    let _log = logging::init();
    // A dataset run keeps its files in a temporary folder (FR-DATA-009).
    // The folder lives longer than the runtime, so no task uses it when the
    // drop deletes it.
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let scratch = locations::is_dataset_run(&args)
        .then(locations::Scratch::new)
        .transpose()
        .context("making the temporary folder")?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(RUNTIME_WORKERS)
        .thread_name("oosst-rt")
        .enable_all()
        .build()?;
    let result = runtime.block_on(station_main(scratch.as_ref()));
    if scratch.is_some() {
        // Before the drop of `scratch`: a task of the runtime has the library
        // open, and Windows does not delete an open file.
        drop(runtime);
    } else {
        // The library is closed. A call of a camera driver that hangs must
        // not hold the process (NFR-REL-012).
        runtime.shutdown_timeout(RUNTIME_END);
    }
    if let Err(error) = &result {
        // The standard error output gets the error from `main`.
        if log_file::is_open() {
            tracing::error!("OOSST stops with an error: {error:#}");
        }
    }
    result
}

async fn station_main(scratch: Option<&locations::Scratch>) -> anyhow::Result<()> {
    #[cfg(windows)]
    raise_timer_resolution();
    // The stored app settings give the start values of `station.port` and
    // `station.open_browser` (apply `restart`); the CLI and the environment
    // win over them.
    // The storage locations (docs/16 §2): the full portable mode selects
    // the settings folder; the stored `station.portable` and
    // `station.data_dir` select the library folder (apply `restart`).
    // An AppImage runs from a read-only mount; `APPIMAGE` is the path of
    // the AppImage file, so its folder is the folder beside the program.
    let exe_dir = std::env::var_os("APPIMAGE")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
        .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf));
    let (os_config, os_data) = locations::os_folders();
    let inputs = locations::Inputs {
        flag: locations::has_flag(std::env::args_os().skip(1)),
        hub: locations::has_hub_flag(std::env::args_os().skip(1)),
        exe_dir: exe_dir.as_deref(),
        os_config: &os_config,
        os_data: &os_data,
    };
    let temporary = scratch.map(locations::Scratch::locations);
    let config_dir = temporary.as_ref().map_or_else(
        || locations::config_dir(&inputs).0,
        |found| found.config_dir.clone(),
    );
    let app_settings = Arc::new(app_settings::AppSettingsStore::load_in(&config_dir));
    let defaults = app_settings.current();
    let resolved = temporary.unwrap_or_else(|| locations::resolve(&inputs, &defaults.station));
    tracing::info!(
        config = %resolved.config_dir.display(),
        library = %resolved.data_dir.display(),
        portable = resolved.portable,
        source = ?resolved.library_source,
        "storage locations"
    );
    locations::init(resolved);
    let (options, record, replay) = match cli::parse(
        std::env::args_os().skip(1),
        std::env::var("OOSST_PORT").ok(),
        std::env::var("OOSST_NO_TRAY").ok(),
        defaults.station.open_browser,
    ) {
        Ok(cli::Parsed::Run(options)) => (options, None, None),
        Ok(cli::Parsed::RecordRaw(options, record)) => (options, Some(record), None),
        Ok(cli::Parsed::Replay(options, replay)) => (options, None, Some(replay)),
        Ok(cli::Parsed::Version) => {
            println!("{}", cli::version_line());
            return Ok(());
        }
        Ok(cli::Parsed::Help) => {
            print!("{}", cli::HELP);
            return Ok(());
        }
        // FR-NET-003, Q-PI-4: the owner of a `--headless` station is lost.
        Ok(cli::Parsed::ResetOwner) => {
            let path = history::default_path();
            let deleted =
                history::HistoryStore::delete_owner_clients(&path).map_err(anyhow::Error::msg)?;
            tracing::info!(deleted, library = %path.display(), "owner clients deleted");
            println!(
                "OOSST reset-owner: {deleted} owner device(s) deleted from {}. \
                 The next --headless start opens the owner claim again.",
                path.display()
            );
            return Ok(());
        }
        // NFR-REL-010: the library does not open.
        Ok(cli::Parsed::RestoreLibrary) => {
            let path = history::default_path();
            let restored = history::repair::restore_damaged(&path).map_err(anyhow::Error::msg)?;
            println!(
                "OOSST restore-library: {} has the backup {} from {}. \
                 The damaged library is {}.",
                path.display(),
                restored.backup,
                restored.utc,
                restored.kept.display()
            );
            if !restored.paired {
                println!(
                    "The damaged library had no readable list of paired devices. Pair them again."
                );
            }
            return Ok(());
        }
        Err(message) => anyhow::bail!(message),
    };
    // Only one station writes the library (NFR-REL-013, A5).
    let library = history::default_path();
    let library_lock = match library_lock::acquire(&library).await {
        library_lock::Start::Free(lock) => lock,
        library_lock::Start::Running(port) => {
            let url = format!("http://127.0.0.1:{port}/");
            let message = format!(
                "OOSST runs already at {url} with the library {}",
                library.display()
            );
            // A service or a script gets an error. A user gets the page.
            if !options.open_browser || record.is_some() || replay.is_some() {
                anyhow::bail!(message);
            }
            println!("{message}");
            return cli::open_browser(&url).context("opening the browser");
        }
        library_lock::Start::Blocked => anyhow::bail!(
            "another OOSST program uses the library {} and does not answer. \
             Stop this program, then start OOSST again",
            library.display()
        ),
    };
    // The log files are beside the library (FR-DATA-010). A dataset run has
    // no folder that stays.
    if scratch.is_none() {
        log_file::open(library.with_file_name(log_file::FOLDER));
    }
    // A station without a screen turns LAN access and mDNS on at its first
    // start (NFR-INST-010). A failure is logged; the station still starts.
    let first_boot = if options.headless {
        match headless::provision(&app_settings, options.first_boot.as_deref()) {
            Ok(result) => Some(result),
            Err(error) => {
                tracing::error!(%error, "headless provisioning failed");
                Some(headless::FirstBoot::Refused { error })
            }
        }
    } else {
        None
    };
    let (commands, command_rx) = mpsc::channel(128);
    let (events, _) = broadcast::channel(2048);
    // The hub subscribes before any producer runs, so it sees every event.
    let stats = Arc::new(diagnostics::StationStats::with_first_boot(first_boot));
    let hub = hub::Hub::new(hub::HubConfig::from_settings(&defaults), Arc::clone(&stats));
    hub.spawn_pump(events.subscribe());
    let (history_store, history_writer) = history::HistoryStore::open(history::default_path())
        .map_err(|reason| {
            anyhow::Error::msg(history::repair::start_error(
                &history::default_path(),
                &reason,
            ))
        })?;
    // Custom targets resolve like built-ins (FR-SCO-008); a read error is
    // visible in the log and the built-ins still work (A10).
    if let Some(hint) = permissions::linux()["hint"].as_str() {
        tracing::warn!(%hint, "device groups missing");
    }
    match targets_api::load_registry(&history_store) {
        Ok(count) => tracing::info!(count, "custom targets loaded"),
        Err(error) => tracing::error!(%error, "custom targets not loaded"),
    }
    tokio::spawn(session_actor::run_actor_with_history(
        command_rx,
        events.clone(),
        Some(history_writer),
    ));

    // Simulator mode replaces both devices (FR-CAP-011, docs/19 §4).
    let simulator = match (&replay, &options.simulate) {
        // `replay` plays a dataset through the simulated devices (FR-DATA-009).
        (Some(replay), _) => {
            let simulator =
                sim::SimDevices::from_dataset(&replay.folder).map_err(anyhow::Error::msg)?;
            println!("OOSST replay: dataset {}", replay.folder.display());
            Some(simulator)
        }
        (None, Some(path)) => {
            // `record-raw --simulate` records in the record mode: the
            // simulated devices lose no data (FR-DATA-009). A live session
            // keeps the real-time behaviour (FR-CAP-011, A4).
            let simulator = if record.is_some() {
                sim::SimDevices::load_recording(path)
            } else {
                sim::SimDevices::load(path)
            }
            .map_err(anyhow::Error::msg)?;
            println!(
                "OOSST simulator: scenario {} ({} shots)",
                path.display(),
                simulator.trajectory().cycles().len()
            );
            Some(simulator)
        }
        (None, None) => None,
    };
    if let Some(simulator) = &simulator {
        commands
            .send(Command::Simulator(Arc::clone(simulator)))
            .await
            .map_err(|_| anyhow::anyhow!("The session actor stopped"))?;
    }
    let camera_settings = Arc::new(match &simulator {
        Some(simulator) => camera::CameraSettingsStore::simulated(Arc::clone(simulator)),
        None => camera::CameraSettingsStore::load(),
    });
    commands
        .send(Command::MeasureRadius(Arc::clone(
            &camera_settings.tracking.measure_radius,
        )))
        .await
        .map_err(|_| anyhow::anyhow!("The session actor stopped"))?;
    commands
        .send(Command::CameraSettings(Arc::clone(&camera_settings)))
        .await
        .map_err(|_| anyhow::anyhow!("The session actor stopped"))?;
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
    logging::apply(app_settings.current().station.log_level);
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
    let audio = Arc::new(match &simulator {
        Some(simulator) => audio::AudioService::with_simulator(Arc::clone(simulator)),
        None => audio::AudioService::new(),
    });
    if simulator.is_some() {
        start_simulated_microphone(&audio, app_settings.current()).await?;
    }
    // The persistent station id (FR-NET-004, docs/16 §4.5).
    let station_id = match history_store
        .writer()
        .station_id(uuid::Uuid::now_v7().to_string())
        .await
    {
        Ok(id) => Some(id),
        Err(error) => {
            tracing::warn!(%error, "station id not read; welcome and mDNS have no id");
            None
        }
    };
    // `network.*` applies at start (`x-apply: restart`, FR-NET-001).
    let start_settings = app_settings.current();
    let network = Arc::new(network_api::NetworkState::new(
        start_settings.network.lan_enabled,
        start_settings.network.mdns,
        station_id,
    ));
    network.set_lane(&start_settings.station);
    let mode = hub_mode::StationMode::from_flag(options.hub);
    // The hub browses `_oosst._tcp` (FR-HUB-002); a station gets `None`.
    let stations = hub_discovery::start(
        mode,
        Arc::clone(&stats),
        (
            start_settings.network.lan_enabled,
            start_settings.network.mdns,
        ),
        Some(
            locations::current()
                .data_dir
                .join(hub_stations_api::FILE_NAME),
        ),
        hub_discovery::browse_mdns,
    );
    if let Some(discovery) = &stations {
        hub_stations_api::restore(discovery);
        hub_identity::watch(Arc::clone(discovery));
    }
    let state = AppState {
        sensors: Arc::new(sensors::Sensors::new(sim::sensors::adapters(
            simulator.as_ref(),
        ))),
        history: Some(history_store),
        commands,
        events,
        camera_settings,
        app_settings,
        audio,
        stats,
        hub,
        pairing: pairing::Pairing::system(),
        network,
        mode,
        stations,
    };
    if let Some(discovery) = &state.stations {
        // The hub copies the finished sessions of its stations (FR-HUB-007).
        hub_collect::watch(state.clone(), Arc::clone(discovery));
    }
    // Only a `--headless` station accepts an owner token (FR-NET-003).
    if options.headless {
        state.pairing.clients().allow_owner();
    }
    // Tokens are checked in memory; the library is read once (FR-NET-003).
    if let Some(history) = &state.history {
        match history.paired_clients() {
            Ok(rows) => state.pairing.clients().load(rows),
            Err(error) => {
                tracing::warn!(%error, "paired clients not loaded; each client must pair again");
            }
        }
    }
    if options.headless {
        state.pairing.open_claim(headless::claim_window(
            start_settings.network.owner_claim_minutes,
        ));
    }
    let debug_events = state.events.clone();
    state
        .camera_settings
        .tracking
        .debug
        .set_publisher(Box::new(move |t_us, data| {
            // No receiver only means that no hub runs yet.
            let _ = debug_events.send(ServerEvent {
                kind: "preview.debug",
                ch: hub::PREVIEW,
                seq: 0,
                t_us,
                data,
                audience: crate::access::Class::Public,
                text: None,
                frame: None,
                session_id: None,
            });
        }));
    if let Err(error) = equipment_api::start(&state).await {
        tracing::warn!(%error, "current equipment profile not applied");
    }
    // The camera path uses the versions from now on (docs/16 §4.7a).
    if let Err(error) = calibration_sync::import(&state).await {
        tracing::warn!(%error, "camera calibrations not imported as versions");
    }
    // The daily backup keeps `storage.backups_keep` automatic backups.
    drop(tokio::spawn(data_api::run_daily(state.clone())));
    // The hub starts no capture task (FR-HUB-001).
    for task in state.mode.tasks() {
        match task {
            hub_mode::Task::Inputs => drop(tokio::spawn(run_inputs(state.clone()))),
            hub_mode::Task::DeviceWatch => drop(tokio::spawn(device_watch::run(state.clone()))),
            hub_mode::Task::Perf => drop(tokio::spawn(perf::run(state.clone(), perf::PERIOD))),
            hub_mode::Task::HoleWatch => drop(tokio::spawn(hole_watch::run(state.clone()))),
        }
    }
    // `replay` (FR-DATA-009) plays the dataset and exits without a server.
    if let (Some(replay), Some(simulator)) = (replay, simulator.clone()) {
        let (expected, counts) = recording::replay(state, simulator, &replay.emit)
            .await
            .map_err(anyhow::Error::msg)?;
        println!(
            "OOSST replay: {} shots, {} sound decisions -> {}",
            expected.shots.len(),
            expected.sound_events.len(),
            replay.emit.display()
        );
        println!("{}", counts.line());
        // A replay that lost data fails (FR-DATA-009, A10).
        counts.check().map_err(anyhow::Error::msg)?;
        return Ok(());
    }
    // `record-raw` (FR-DATA-009) records a dataset and exits without a server.
    if let Some(record) = record {
        let out = record.out.clone();
        let recorded = recording::record_raw(state, record, options.simulate.as_deref())
            .await
            .map_err(anyhow::Error::msg)?;
        println!("{}", recorded.line(&out));
        return Ok(());
    }

    start_sensors(&state, &start_settings.sensors).await?;
    let lan_enabled = start_settings.network.lan_enabled;
    let listener = network::bind(
        lan_enabled,
        cli::candidate_ports(options.port, defaults.station.port),
    )
    .await
    .context("binding the OOSST station port")?;
    let address = listener.local_addr()?;
    let port = address.port();
    let url = format!("http://127.0.0.1:{port}/");
    let policy = security::shared(security::Policy::from_env(port));
    library_lock.publish(port);
    println!("OOSST station ready at {url} (listening on {address})");
    if options.hub {
        println!("OOSST hub mode: no camera, no microphone and no shooting session");
    }
    tracing::info!(%address, lan_enabled, "station bound");
    if lan_enabled {
        let hosts = tokio::task::spawn_blocking(move || network::current_hosts(port))
            .await
            .context("reading the network interfaces")?;
        let lan =
            network::LanHosts::new(security::Policy::from_env(port), Arc::clone(&policy), hosts);
        println!("OOSST LAN access is on. Other devices can open the station at:");
        for address in lan.hosts() {
            println!("  http://{}/", address.host);
        }
        if lan.hosts().is_empty() {
            println!("  (no LAN address found; the list refreshes every 10 s)");
        }
        tracing::info!(hosts = ?lan.hosts(), "LAN access on");
        lan.spawn_refresh(port);
    }
    let advertisement = Arc::new(std::sync::Mutex::new(
        advertise(&state, &start_settings, port).await,
    ));
    watch_lane(&state, Arc::clone(&advertisement), port);
    if !lan_enabled {
        println!(
            "OOSST LAN access is off: only this computer can connect. \
             Turn it on in Settings > Network, then restart."
        );
    }
    let quit = Arc::new(tokio::sync::Notify::new());
    let commands = state.commands.clone();
    let tray_inputs = tray::Inputs {
        hub: state.hub.clone(),
        camera: Arc::clone(&state.camera_settings),
        url: url.clone(),
        quit: Arc::clone(&quit),
    };
    let per_address = match state.mode {
        hub_mode::StationMode::Station => connections::PER_ADDRESS,
        hub_mode::StationMode::Hub => connections::HUB_PER_ADDRESS,
    };
    let listener = connections::Connections::new(listener, per_address, Arc::clone(&state.stats));
    let app = router(state, policy);
    if options.open_browser {
        if let Err(error) = cli::open_browser(&url) {
            tracing::warn!(%error, "could not open the browser; open the URL manually");
        }
    }
    tray::start(options.tray, tray_inputs);
    let reason = tokio::select! {
        // The peer address decides the role (FR-NET-003, docs/17 §2).
        result = std::future::IntoFuture::into_future(axum::serve(
            // `tap_io` gives the peer address to the handlers.
            axum::serve::ListenerExt::tap_io(listener, |_| ()),
            app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )) => {
            stop_advertisement(&advertisement).await;
            return result.context("serving station");
        }
        reason = stop_request::wait(&quit) => reason,
    };
    stop_request::announce(reason);
    stop_advertisement(&advertisement).await;
    shut_down(&commands).await;
    // The next station can open the library now.
    drop(library_lock);
    Ok(())
}

/// Gives the sensors to the session actor and opens the selected ones when
/// `sensors.enabled` is true (FR-SEN-002). The offline commands and the hub
/// use no sensor.
async fn start_sensors(
    state: &AppState,
    settings: &oosst_core::settings::SensorSettings,
) -> anyhow::Result<()> {
    if !state.mode.has_devices() {
        return Ok(());
    }
    state
        .commands
        .send(Command::Sensors(Arc::clone(&state.sensors)))
        .await
        .map_err(|_| anyhow::anyhow!("The session actor stopped"))?;
    let selected = state.history.as_ref().map(|store| store.selected_sensors());
    let selected = selected.unwrap_or_else(|| Ok(Default::default()));
    let selected = selected.unwrap_or_else(|error| {
        tracing::warn!(%error, "selected sensors not loaded");
        Default::default()
    });
    state.sensors.restore(selected, settings);
    Ok(())
}

/// Starts the mDNS advertisement when LAN access and `network.mdns` were
/// on at start (FR-NET-004, ADR-013). A failure is logged and shown in
/// `GET /api/v1/network`; the station runs without it (A10).
async fn advertise(
    state: &AppState,
    settings: &oosst_core::settings::Settings,
    port: u16,
) -> Option<mdns::Advertisement> {
    // The hub does not advertise `_oosst._tcp` (FR-HUB-002, docs/17 §1).
    if !state.mode.advertises() {
        state.network.set_mdns(mdns::State::Off("hub_mode"));
        return None;
    }
    let (lan_enabled, mdns_on) = (settings.network.lan_enabled, settings.network.mdns);
    let id = state.network.station_id().map(str::to_owned);
    let lane_name = settings.station.lane_name.clone();
    let lane_number = settings.station.lane_number;
    let started = tokio::task::spawn_blocking(move || {
        let host_name = network::host_name();
        let record = || {
            let station = mdns::Station {
                id: id.as_deref(),
                lane_name: lane_name.as_deref(),
                lane_number,
                host_name: host_name.as_deref(),
            };
            mdns::service_record(&station, port)
        };
        mdns::start(lan_enabled, mdns_on, record, mdns::open_daemon)
    })
    .await;
    let advertisement = match started {
        Ok(advertisement) => advertisement,
        Err(error) => {
            tracing::warn!(%error, "mDNS advertisement not started");
            state
                .network
                .set_mdns(mdns::State::Failed(format!("start failed: {error}")));
            return None;
        }
    };
    match advertisement.state() {
        mdns::State::Advertising { instance, host } => {
            println!(
                "OOSST mDNS: {instance} on http://{}:{port}/",
                host.trim_end_matches('.')
            );
        }
        mdns::State::Failed(error) => {
            println!("OOSST mDNS advertisement failed: {error}. The IP addresses still work.");
        }
        mdns::State::Off(_) => {}
    }
    state.network.set_mdns(advertisement.state().clone());
    Some(advertisement)
}

/// The mDNS advertisement. The lane watch and the shutdown share it.
type SharedAdvertisement = Arc<std::sync::Mutex<Option<mdns::Advertisement>>>;

/// Updates the mDNS record when `station.lane_name` or
/// `station.lane_number` changes (FR-PAR-019). These settings apply
/// live. The settings publish step gives each change
/// (`NetworkState::set_lane`). The task runs only while the station
/// advertises.
fn watch_lane(state: &AppState, advertisement: SharedAdvertisement, port: u16) {
    let advertising = matches!(
        lock(&advertisement)
            .as_ref()
            .map(mdns::Advertisement::state),
        Some(mdns::State::Advertising { .. })
    );
    if !advertising {
        return;
    }
    let network = Arc::clone(&state.network);
    let mut changes = network.lane_changes();
    changes.mark_unchanged();
    tokio::spawn(async move {
        while changes.changed().await.is_ok() {
            let (lane_name, lane_number) = changes.borrow_and_update().clone();
            let (advertisement, network_state) = (Arc::clone(&advertisement), Arc::clone(&network));
            let updated = tokio::task::spawn_blocking(move || {
                let host_name = network::host_name();
                let station = mdns::Station {
                    id: network_state.station_id(),
                    lane_name: lane_name.as_deref(),
                    lane_number,
                    host_name: host_name.as_deref(),
                };
                let record = mdns::service_record(&station, port)?;
                let mut advertisement = lock(&advertisement);
                let Some(advertisement) = advertisement.as_mut() else {
                    return Ok(None);
                };
                advertisement.update(&record)?;
                Ok::<_, String>(Some(advertisement.state().clone()))
            })
            .await;
            match updated {
                Ok(Ok(Some(state))) => network.set_mdns(state),
                // The station stopped the advertisement.
                Ok(Ok(None)) => return,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "mDNS lane update failed; the old record stays")
                }
                Err(error) => tracing::warn!(%error, "mDNS lane update failed"),
            }
        }
    });
}

fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Withdraws the mDNS record (goodbye packets) and stops the responder.
async fn stop_advertisement(advertisement: &SharedAdvertisement) {
    let advertisement = lock(advertisement).take();
    if let Some(advertisement) = advertisement {
        if let Err(error) = tokio::task::spawn_blocking(move || advertisement.stop()).await {
            tracing::warn!(%error, "mDNS advertisement not stopped");
        }
    }
}

/// The longest wait for the session actor to commit and close the history
/// library at shutdown.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);

/// Stops the station: the session actor commits the open session data and
/// closes the history library (NFR-REL-001). A session that was open shows
/// as `recovered` at the next start (docs/12 §2).
async fn shut_down(commands: &mpsc::Sender<Command>) {
    let (reply, result) = oneshot::channel();
    let closed = async {
        commands
            .send(Command::Shutdown(reply))
            .await
            .map_err(|_| "the session actor stopped".to_owned())?;
        result
            .await
            .map_err(|_| "the session actor stopped".to_owned())?
    };
    match time::timeout(SHUTDOWN_TIMEOUT, closed).await {
        Ok(Ok(())) => tracing::info!("history library closed"),
        Ok(Err(error)) => tracing::warn!(%error, "history library not closed correctly"),
        Err(_) => tracing::warn!(
            timeout_s = SHUTDOWN_TIMEOUT.as_secs(),
            "history library not closed in time"
        ),
    }
}

/// The largest request body of the API (NFR-SEC-003). A larger body gets
/// 413 before a handler reads it. Only the session file import
/// (`POST /api/v1/history/import`) has a larger limit.
pub(crate) const API_BODY_LIMIT: usize = 2 * 1024 * 1024;

/// The longest text of a refusal that the station copies into the
/// error message. A serde message is short; a longer text is cut.
const REJECTION_TEXT_LIMIT: usize = 4 * 1024;

/// Gives each error answer the error body of docs/17 §4 (FR-NET-008,
/// NFR-SEC-003). axum and the older handlers answer with plain text, or
/// with no body (405). An answer with another content type stays as it is.
/// - 413 (the body limit) becomes 413 `too_large`.
/// - 422 (the JSON body does not match the type of the route), 415 (a body
///   without the JSON content type) and 400 become 400 `invalid_args` with
///   the text as the message.
/// - Each other status stays, with its code and the text as the message.
async fn refusals_as_json(response: Response) -> Response {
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
fn error_code(status: StatusCode) -> &'static str {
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
const FILE_ROUTE: &str = "/api/v1/history/import";

/// Refuses an API body that is not a JSON object with 400 `invalid_args`
/// (NFR-SEC-003). serde also reads a struct from a JSON array, so without
/// this check the body `[]` is a request with only default values. An
/// empty body passes: the handler decides if it needs one.
async fn json_object_body(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    if request.uri().path() == FILE_ROUTE {
        return next.run(request).await;
    }
    let (parts, body) = request.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, API_BODY_LIMIT).await else {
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
async fn change_task(request: axum::extract::Request, next: axum::middleware::Next) -> Response {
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
fn router(state: AppState, policy: security::SharedPolicy) -> Router {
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
            axum::routing::post(archive_api::import)
                // A session file holds the streams; 1 GiB covers long sessions.
                .layer(axum::extract::DefaultBodyLimit::max(1 << 30)),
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

/// Starts the simulated microphone, so the simulator needs no setup
/// before a camera session (FR-CAP-011).
async fn start_simulated_microphone(
    audio: &Arc<audio::AudioService>,
    settings: Arc<oosst_core::settings::Settings>,
) -> anyhow::Result<()> {
    let config = audio::AudioConfig::from_settings(sim::MICROPHONE_ID, &settings);
    let audio = Arc::clone(audio);
    tokio::task::spawn_blocking(move || audio.start(config, settings))
        .await
        .context("starting the simulated microphone")?
        .map_err(anyhow::Error::msg)
}

async fn audio_devices(State(state): State<AppState>) -> Result<Json<Value>, (StatusCode, String)> {
    let audio = Arc::clone(&state.audio);
    tokio::task::spawn_blocking(move || audio.devices())
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map(Json)
        .map_err(|error| (StatusCode::SERVICE_UNAVAILABLE, error))
}

async fn audio_status(State(state): State<AppState>) -> Json<Value> {
    Json(state.audio.status())
}

/// `POST /api/v1/audio/start`. The removed field `fire_mode` gives 400
/// `invalid_args`: the station labels each candidate (FR-SHOT-015).
async fn audio_start(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    if body.get("fire_mode").is_some() {
        return shooters_api::ApiError::removed_field(
            "fire_mode",
            "The field fire_mode is removed. The station labels each sound as live or dry",
        )
        .into_response();
    }
    match serde_json::from_value::<audio::AudioConfig>(body) {
        Ok(config) => audio_start_with(&state, config).await.into_response(),
        Err(error) => {
            shooters_api::ApiError::new(StatusCode::BAD_REQUEST, "invalid_args", error.to_string())
                .into_response()
        }
    }
}

async fn audio_start_with(
    state: &AppState,
    config: audio::AudioConfig,
) -> Result<Json<Value>, (StatusCode, String)> {
    let patch = config
        .settings_patch()
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    let settings = patch_app_settings(state, patch).await?;
    let audio = Arc::clone(&state.audio);
    tokio::task::spawn_blocking(move || audio.start(config, settings))
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    Ok(Json(state.audio.status()))
}

async fn audio_stop(State(state): State<AppState>) -> Result<Json<Value>, StatusCode> {
    let audio = Arc::clone(&state.audio);
    tokio::task::spawn_blocking(move || audio.stop_by_user())
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(state.audio.status()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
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
    patch_app_settings(
        &state,
        json!({"audio": {"abs_threshold_db": request.threshold_dbfs}}),
    )
    .await?;
    Ok(Json(state.audio.status()))
}

/// Applies a validated settings patch, saves it and gives it to the audio
/// service and the vision worker (A3: one settings document).
async fn patch_app_settings(
    state: &AppState,
    patch: Value,
) -> Result<Arc<oosst_core::settings::Settings>, (StatusCode, String)> {
    equipment_api::patch_settings(state, patch)
        .await
        .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PresetRequest {
    preset: oosst_core::settings::AudioPreset,
}

/// Selects an audio preset and writes its bundle (docs/09 §5.1a).
async fn audio_set_preset(
    State(state): State<AppState>,
    Json(request): Json<PresetRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let settings = patch_app_settings(
        &state,
        oosst_core::audio::gates::preset_patch(request.preset),
    )
    .await?;
    Ok(Json(json!({"settings": *settings})))
}

/// What-if replay of the recent audio events (FR-SHOT-012, docs/09 §5.3).
/// The settings validator checks the patch (A2). The session actor
/// replays the events with the patched settings (A5). Nothing is stored.
async fn audio_what_if(State(state): State<AppState>, Json(patch): Json<Value>) -> Response {
    let settings = match state.app_settings.current().apply_patch(&patch) {
        Ok(settings) => Arc::new(settings),
        Err(error) => {
            return (StatusCode::BAD_REQUEST, Json(json!({"errors": error.0}))).into_response();
        }
    };
    let fingerprints = oosst_core::audio::FireKind::ALL
        .into_iter()
        .filter_map(|kind| Some((kind, state.audio.fingerprint(kind)?)))
        .collect();
    let (reply, result) = oneshot::channel();
    let command = Command::WhatIf {
        settings,
        fingerprints,
        live_fire_mode: state.audio.live_fire_mode(),
        reply,
    };
    if state.commands.send(command).await.is_err() {
        return (StatusCode::SERVICE_UNAVAILABLE, "The session actor stopped").into_response();
    }
    match result.await {
        Ok(body) => Json(body).into_response(),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "The session actor stopped").into_response(),
    }
}

/// The candidate's audio snippet as WAV (docs/09 §8, FR-SHOT-009).
#[derive(Deserialize)]
struct EnvelopeQuery {
    since_us: Option<i64>,
}

/// The live envelope of the last 5 s (FR-SHOT-013, docs/17 §4).
async fn audio_envelope(
    State(state): State<AppState>,
    Query(query): Query<EnvelopeQuery>,
) -> Json<Value> {
    Json(state.audio.envelope_json(query.since_us))
}

async fn audio_snippet(State(state): State<AppState>, Path(id): Path<u64>) -> Response {
    match state.audio.snippet_wav(id) {
        Some(bytes) => ([(header::CONTENT_TYPE, "audio/wav")], bytes).into_response(),
        None => (StatusCode::NOT_FOUND, "No snippet for this sound event").into_response(),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TeachRequest {
    fire_kind: oosst_core::audio::FireKind,
}

/// Starts a teach run of one fire kind (FR-SHOT-005, docs/09 §5.1).
async fn audio_start_teach(
    State(state): State<AppState>,
    Json(request): Json<TeachRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    state
        .audio
        .start_teach(request.fire_kind)
        .map(Json)
        .map_err(|error| (StatusCode::CONFLICT, error))
}

/// "Save" of the teach run: the fingerprint goes to the current equipment
/// profile (FR-SHOT-005).
async fn audio_finish_teach(
    State(state): State<AppState>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let (kind, print) = equipment_api::change_fingerprints(&state, |audio| audio.finish_teach())
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?
        .map_err(|error| (StatusCode::CONFLICT, error))?;
    Ok(Json(json!({"fire_kind": kind, "fingerprint": print})))
}

/// Cancels the teach run (FR-SHOT-005).
async fn audio_cancel_teach(State(state): State<AppState>) -> StatusCode {
    if state.audio.cancel_teach() {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::NOT_FOUND
    }
}

/// Deletes the fingerprint of the fire kind from the current equipment
/// profile (FR-SHOT-005).
async fn audio_delete_fingerprint(
    State(state): State<AppState>,
    Path(fire_kind): Path<oosst_core::audio::FireKind>,
) -> StatusCode {
    let change = equipment_api::change_fingerprints(&state, |audio| {
        if audio.delete_fingerprint(fire_kind) {
            Ok(())
        } else {
            Err("No fingerprint".to_owned())
        }
    });
    match change.await {
        Ok(Ok(())) => StatusCode::NO_CONTENT,
        Ok(Err(_)) => StatusCode::NOT_FOUND,
        Err(error) => {
            tracing::warn!(%error, "shot fingerprints not stored");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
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

async fn info(State(state): State<AppState>) -> Json<Value> {
    let simulator = state.camera_settings.simulator();
    let lane = network::lane(&state.app_settings.current().station);
    Json(json!({
        "name": "OOSST",
        "version": env!("CARGO_PKG_VERSION"),
        "simulator": true,
        // `simulated` when `--simulate` replaced the real devices.
        "devices": if simulator.is_some() { "simulated" } else { "native" },
        "scenario": simulator.map(|simulator| simulator.scenario.name.clone()),
        // The system and the camera back end (NFR-PORT-001, docs/17 §4.1).
        "platform": station_platform::info(std::env::consts::OS, simulator.is_some()),
        // `station` or `hub` (FR-HUB-001, docs/17 §4.1).
        "mode": state.mode,
        // The hub reads them for a station added by address (FR-HUB-002).
        "station_id": state.network.station_id(),
        "station_name": lane.name,
        "lane_number": lane.number,
        // Another value for each run: two stations with one station id
        // give two epochs (FR-HUB-002).
        "epoch": state.hub.epoch(),
        // A hub shows a lane with a wrong clock (FR-HUB-004).
        "time_unix_ms": hub_discovery::now_unix_ms(),
    }))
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

async fn cameras(State(state): State<AppState>) -> Result<Json<Value>, (StatusCode, String)> {
    let cameras = camera_call(&state, camera::enumerate)
        .await?
        .map_err(|error| (StatusCode::SERVICE_UNAVAILABLE, error))?;
    Ok(Json(
        serde_json::to_value(cameras).unwrap_or(Value::Array(Vec::new())),
    ))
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
        "sources": setting_sources(&state),
        "load_error": state.app_settings.load_error(),
    }))
}

/// Validated RFC 7386 merge patch (docs/17 §4.2); invalid patches change
/// nothing and return every violation.
async fn app_settings_patch(
    State(state): State<AppState>,
    axum::Extension(role): axum::Extension<access::Role>,
    Json(patch): Json<Value>,
) -> Response {
    // A coach cannot change `network.*` and `station.*` (FR-NET-003).
    if !access::settings_patch_allowed(role, &patch) {
        state.stats.role_refused();
        return access::not_allowed(role, "the network and station settings");
    }
    // Live settings reach the vision worker on its next frame.
    match equipment_api::patch_settings(&state, patch).await {
        Ok(settings) => Json(json!({
            "settings": *settings,
            "sources": setting_sources(&state),
        }))
        .into_response(),
        Err(error) => (StatusCode::BAD_REQUEST, Json(json!({"errors": error.0}))).into_response(),
    }
}

/// The source layer of each setting without its default (FR-SET-012).
fn setting_sources(state: &AppState) -> Value {
    json!(oosst_core::settings::Settings::leaf_sources(
        &state.app_settings.base(),
        &state.app_settings.equipment_layer(),
    ))
}

async fn settings(State(state): State<AppState>) -> Json<Value> {
    Json(serde_json::to_value(state.camera_settings.snapshot()).unwrap_or(Value::Null))
}

async fn trace_settings(State(state): State<AppState>) -> Json<oosst_core::trace::TraceSettings> {
    Json(state.camera_settings.snapshot().trace)
}

/// `PUT /api/v1/settings/trace` body.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TraceSettingsRequest {
    outside_hold_ms: u32,
}

async fn update_trace_settings(
    State(state): State<AppState>,
    Json(request): Json<TraceSettingsRequest>,
) -> Result<Json<oosst_core::trace::TraceSettings>, (StatusCode, String)> {
    let settings = oosst_core::trace::TraceSettings {
        outside_hold_ms: request.outside_hold_ms,
    };
    camera_call(&state, move |store| store.save_trace_settings(settings))
        .await?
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
    camera_call(&state, move |settings| {
        camera::select_device(settings, &request.device_id)
    })
    .await?
    .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    apply_selected_camera(&state).await?;
    Ok(Json(
        serde_json::to_value(state.camera_settings.snapshot()).unwrap_or(Value::Null),
    ))
}

/// Stores the selected camera in the current equipment profile. Then makes
/// its calibration current, because the scale of a version belongs to the
/// camera that measured it (FR-CAL-015, docs/10 §8).
async fn apply_selected_camera(state: &AppState) -> Result<(), (StatusCode, String)> {
    // The camera path uses the new camera now, also when the save fails.
    let imported = calibration_sync::import_selected(state).await;
    save_equipment_camera(state).await?;
    imported.map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn camera_modes(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, String)> {
    camera_call(&state, move |settings| {
        let mut modes = camera::modes(&id, settings)?;
        // The mode in use when the camera lost its saved mode.
        modes["fallback_mode"] = json!(settings.fallback_mode(&id));
        Ok(Json(modes))
    })
    .await?
    .map_err(|error: String| (StatusCode::SERVICE_UNAVAILABLE, error))
}

async fn camera_set_mode(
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

async fn camera_controls(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, String)> {
    camera_call(&state, move |settings| camera::controls(&id, settings))
        .await?
        .and_then(|controls| serde_json::to_value(controls).map_err(|error| error.to_string()))
        .map(Json)
        .map_err(|error| (StatusCode::SERVICE_UNAVAILABLE, error))
}

async fn camera_set_control(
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
async fn save_equipment_camera(state: &AppState) -> Result<(), (StatusCode, String)> {
    equipment_api::save_camera(state)
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn camera_performance(State(state): State<AppState>, Path(id): Path<String>) -> Json<Value> {
    Json(
        state
            .camera_settings
            .performance_for(&id)
            .unwrap_or(Value::Null),
    )
}

/// The disc radius of the last 10 s, or `null` (FR-DET-014).
async fn camera_radius(State(state): State<AppState>, Path(id): Path<String>) -> Json<Value> {
    Json(state.camera_settings.radius_for(&id).unwrap_or(Value::Null))
}

/// The preview limits of one client (`preview.max_fps`, `preview.max_width`,
/// scope client; FR-SET-001, docs/08 §8.2).
#[derive(Deserialize)]
struct PreviewQuery {
    max_fps: Option<u32>,
    max_width: Option<u32>,
}

async fn camera_preview(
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
    let (frames, mut receiver) = mpsc::channel::<Result<Vec<u8>, String>>(2);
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

async fn camera_lock_scale(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<ScaleLockRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let target_json = target_data(&request.target_id)
        .ok_or_else(|| (StatusCode::BAD_REQUEST, "Unknown target id".to_owned()))?;
    let target: oosst_core::Target = serde_json::from_str(&target_json)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    let (camera_id, target_id) = (id.clone(), request.target_id.clone());
    let calibration = camera_call(&state, move |settings| {
        camera::lock_scale(&camera_id, &target_id, target.black.diameter_mm, settings)
    })
    .await?
    .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    calibration_sync::record(
        &state,
        &id,
        &request.target_id,
        history::calibration::VersionReason::Wizard,
        calibration_sync::CameraChange::Scale,
    )
    .await
    .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?;
    serde_json::to_value(calibration)
        .map(Json)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))
}

async fn camera_set_zero(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<ZeroCalibrationRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let (camera_id, target_id) = (id.clone(), request.target_id.clone());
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

#[derive(Deserialize)]
struct TracesQuery {
    shots: String,
    #[serde(default = "default_before_ms")]
    before_ms: i64,
    #[serde(default = "default_after_ms")]
    after_ms: i64,
}
fn default_before_ms() -> i64 {
    1000
}
fn default_after_ms() -> i64 {
    500
}

/// `GET /api/v1/history/sessions/{id}/traces` (FR-REP-004, FR-PAR-004).
async fn history_traces(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<TracesQuery>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let numbers = query
        .shots
        .split(',')
        .filter(|part| !part.is_empty())
        .map(str::parse::<usize>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| (StatusCode::BAD_REQUEST, "Shots must be numbers".to_owned()))?;
    if let Some(message) = history::traces_query_error(&numbers, query.before_ms, query.after_ms) {
        return Err((StatusCode::BAD_REQUEST, message));
    }
    let store = state.history.ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "History unavailable".to_owned(),
    ))?;
    tokio::task::spawn_blocking(move || {
        store.traces(&id, &numbers, query.before_ms, query.after_ms)
    })
    .await
    .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
    .map_err(|error| {
        let status = if error.contains("not found") {
            StatusCode::NOT_FOUND
        } else {
            StatusCode::INTERNAL_SERVER_ERROR
        };
        (status, error)
    })?
    .map(Json)
    .ok_or((StatusCode::NOT_FOUND, "Session not found".to_owned()))
}

/// `GET /api/v1/history/sessions/{id}/episodes/{number}` (FR-REP-005).
async fn history_episode(
    State(state): State<AppState>,
    Path((id, number)): Path<(String, i64)>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let store = state.history.ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "History unavailable".to_owned(),
    ))?;
    tokio::task::spawn_blocking(move || store.episode(&id, number))
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?
        .map(Json)
        .ok_or((StatusCode::NOT_FOUND, "Episode not found".to_owned()))
}

/// `GET /api/v1/history/progress` (FR-HIST-002…004).
async fn history_progress(
    State(state): State<AppState>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let store = state.history.ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "History unavailable".to_owned(),
    ))?;
    tokio::task::spawn_blocking(move || store.progress())
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map(Json)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))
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

/// The current session snapshot from the actor, for a `welcome` sent
/// before any `state` message was published (docs/17 §3.4). Bounded wait.
async fn session_snapshot_value(state: &AppState) -> Option<Value> {
    let (reply, result) = oneshot::channel();
    let answer = async {
        state.commands.send(Command::Snapshot(reply)).await.ok()?;
        result.await.ok()
    };
    let mut snapshot = time::timeout(Duration::from_millis(250), answer)
        .await
        .ok()??;
    // The same bounded form as a `state` message (FR-NET-010).
    Some(snapshot.wire_value())
}

/// The document of a built-in or a custom target (FR-SCO-001, FR-SCO-008).
fn target_data(id: &str) -> Option<std::borrow::Cow<'static, str>> {
    builtin_target(id)
        .map(std::borrow::Cow::Borrowed)
        .or_else(|| target_registry::get(id).map(|json| std::borrow::Cow::Owned(json.to_string())))
}

/// The bundled document of a built-in target.
fn builtin_target(id: &str) -> Option<&'static str> {
    match id {
        "issf_10m_air_pistol" => Some(include_str!(
            "../../../data/targets/issf_10m_air_pistol.json"
        )),
        "issf_10m_air_rifle" => Some(include_str!(
            "../../../data/targets/issf_10m_air_rifle.json"
        )),
        "issf_25m_precision_pistol" => Some(include_str!(
            "../../../data/targets/issf_25m_precision_pistol.json"
        )),
        "issf_25m_rapid_fire_pistol" => Some(include_str!(
            "../../../data/targets/issf_25m_rapid_fire_pistol.json"
        )),
        "issf_50m_rifle" => Some(include_str!("../../../data/targets/issf_50m_rifle.json")),
        _ => None,
    }
}

/// The camera samples that the input loop forwarded last.
#[derive(Clone, Debug, Default)]
pub(crate) struct CameraCursor {
    /// Newest classified sample.
    classified: Option<camera::LivePosition>,
    /// Newest provisional sample seq.
    provisional: Option<u64>,
    /// Calibration version of the forwarded samples (FR-CAL-015).
    calib_version: Option<String>,
    /// The times of the forwarded samples, for the shot decider.
    forwarded: shot_decision::Forwarded,
}

/// Forwards every classified camera sample since the last call, valid or
/// rejected, in order and at its own time (A6, FR-TRK-001). Then forwards
/// the held sample as provisional, once (FR-DET-009, docs/08 §6.2). A
/// sample that is classified before a call is forwarded classified only.
pub(crate) async fn forward_camera_samples(
    store: &camera::CameraSettingsStore,
    commands: &mpsc::Sender<Command>,
    id: &str,
    target_id: &str,
    cursor: &mut CameraCursor,
) -> camera::LiveAims {
    let aims = store.live_aims_since(id, target_id, cursor.classified, cursor.provisional);
    let run = |position: Option<camera::LivePosition>| position.map(|position| position.run);
    if run(aims.latest) != run(cursor.classified) {
        // The frame numbers of the former capture run do not apply.
        cursor.provisional = None;
    }
    cursor.classified = aims.latest;
    // The session actor records a version change before the first sample
    // of the new version (FR-CAL-015).
    let first = aims.samples.first().or(aims.provisional.as_ref());
    if let (Some(first), Some(version_id)) = (first, aims.calib_version_id.as_ref()) {
        if cursor.calib_version.as_ref() != Some(version_id) {
            cursor.calib_version = Some(version_id.clone());
            let _ = commands
                .send(Command::CalibrationVersion {
                    at: first.at,
                    version_id: version_id.clone(),
                })
                .await;
        }
    }
    for sample in &aims.samples {
        let _ = commands.send(Command::CameraSample(*sample)).await;
        cursor.forwarded.classified_at = cursor.forwarded.classified_at.max(Some(sample.at));
    }
    cursor.forwarded.newest_at = cursor
        .forwarded
        .newest_at
        .max(cursor.forwarded.classified_at);
    // The held sample is newer than every classified sample. It stays in
    // its slot until the next frame, so forward each one once.
    if let Some(held) = aims.provisional {
        if cursor.provisional != Some(held.sample.seq) {
            cursor.provisional = Some(held.sample.seq);
            let _ = commands.send(Command::CameraSample(held)).await;
            cursor.forwarded.newest_at = cursor.forwarded.newest_at.max(Some(held.at));
        }
    }
    aims
}

/// The vision thread wakes the input loop for each frame, so the aim latency
/// does not depend on the phase between the frames and this tick
/// (NFR-LAT-001). Shot decisions run every `INPUT_TICK`, so the wait adds at
/// most 5 ms to the shot latency (NFR-LAT-004). The tick also forwards the
/// samples of a wake that the loop did not see. The session snapshot and the capture control run
/// every `HOUSEKEEPING_TICKS` ticks (20 ms). An idle station has only the
/// housekeeping ticks.
const INPUT_TICK: Duration = Duration::from_millis(5);
const HOUSEKEEPING_TICKS: u32 = 4;

/// Forwards the new camera samples and reports a stall as a tracking loss.
async fn forward_and_watch(
    state: &AppState,
    id: &str,
    target_id: &str,
    cursor: &mut CameraCursor,
    visible: &mut bool,
) {
    // The actor's aiming machine finds a tracking loss from the
    // rejected samples. This loop reports a loss only when no
    // sample arrives for `trace.gap_break_ms` (a stall).
    let aims = forward_camera_samples(
        &state.camera_settings,
        &state.commands,
        id,
        target_id,
        cursor,
    )
    .await;
    if aims.samples.iter().any(|sample| sample.aim.is_some()) {
        *visible = true;
    }
    // In a replay, the stall check runs on the data clock (FR-DATA-009).
    let now = state
        .camera_settings
        .decision_clock(cursor.forwarded.newest_at, Instant::now());
    let stalled = aims
        .last_sample_at
        .is_none_or(|at| now.saturating_duration_since(at) > aims.gap_break);
    if *visible && stalled {
        *visible = false;
        let _ = state.commands.send(Command::TrackingLost).await;
    }
}

async fn run_inputs(state: AppState) {
    let mut ticker = time::interval(INPUT_TICK);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut decider = shot_decision::ShotDecider::default();
    let mut camera_cursor = CameraCursor::default();
    let mut camera_session = None;
    let mut camera_visible = false;
    let mut opener = camera_opener::CameraOpener::new();
    let mut tick = 0_u32;
    // The camera that the last housekeeping tick forwards from, with the
    // session target.
    let mut forwarding: Option<(String, String)> = None;
    // The input view, camera-session flag and camera of the last housekeeping tick.
    let mut last: Option<(session_actor::InputView, bool, Option<String>)> = None;
    loop {
        // The tick goes first: many frames cannot stop the shot decisions.
        tokio::select! {
            biased;
            _ = ticker.tick() => {}
            () = state.camera_settings.tracking.samples_ready.notified() => {
                if let Some((id, target_id)) = forwarding.as_ref() {
                    forward_and_watch(
                        &state,
                        id,
                        target_id,
                        &mut camera_cursor,
                        &mut camera_visible,
                    )
                    .await;
                }
                continue;
            }
        }
        let housekeeping = tick.is_multiple_of(HOUSEKEEPING_TICKS);
        tick = tick.wrapping_add(1);
        if !housekeeping {
            if let Some((id, target_id)) = forwarding.as_ref() {
                forward_and_watch(
                    &state,
                    id,
                    target_id,
                    &mut camera_cursor,
                    &mut camera_visible,
                )
                .await;
            }
            // Shot decisions every tick, with the snapshot of the last
            // housekeeping tick (at most 15 ms old).
            if let Some((snapshot, active, selected)) = last.as_ref() {
                let forwarded = camera_cursor.forwarded;
                if !audio_step(
                    &state,
                    &mut decider,
                    snapshot,
                    (*active, selected.as_deref()),
                    forwarded,
                )
                .await
                {
                    return;
                }
            }
            continue;
        }
        // Only the session fields: a copy of the whole snapshot would grow
        // with the session and stop the actor each 20 ms (NFR-REL-002).
        let (reply, result) = oneshot::channel();
        if state
            .commands
            .send(Command::InputView(reply))
            .await
            .is_err()
        {
            break;
        }
        let Ok(snapshot) = result.await else { break };
        let selected = state.camera_settings.selected_camera();
        let active = snapshot.needs_devices(decider.is_open(), Instant::now());
        forwarding = None;
        if camera_session != snapshot.session_id {
            camera_session.clone_from(&snapshot.session_id);
            camera_cursor = CameraCursor::default();
        }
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
            state.audio.want_for_session();
            if let Some(id) = selected.as_ref() {
                state.camera_settings.stop_other_session_captures(id);
                let running = state.camera_settings.is_capturing(id);
                let settings = Arc::clone(&state.camera_settings);
                let camera_id = id.clone();
                let open = move || camera::ensure_session_capture(camera_id, settings);
                if let Err(error) = opener.keep_open(id, running, open).await {
                    // The camera is lost while a session wants it
                    // (FR-CAP-008): retry every second (docs/14 §10).
                    state.camera_settings.link.lost(id, &error, None);
                }
                forward_and_watch(
                    &state,
                    id,
                    &snapshot.target_id,
                    &mut camera_cursor,
                    &mut camera_visible,
                )
                .await;
                forwarding = Some((id.clone(), snapshot.target_id.clone()));
            }
        } else {
            opener.release();
            state.audio.release_session();
            state.camera_settings.stop_session_capture();
            camera_cursor = CameraCursor::default();
            camera_visible = false;
            // No session wants the camera, so a loss is not retried.
            if state.camera_settings.link.status() == device_link::LinkStatus::Lost {
                state.camera_settings.link.idle();
            }
        }
        let forwarded = camera_cursor.forwarded;
        if !audio_step(
            &state,
            &mut decider,
            &snapshot,
            (active, selected.as_deref()),
            forwarded,
        )
        .await
        {
            return;
        }
        last = Some((snapshot, active, selected));
        // Without a camera session, a microphone capture and a decision,
        // only the housekeeping has work.
        if !active && !decider.is_open() && !state.audio.is_running() {
            ticker.reset_after(INPUT_TICK * HOUSEKEEPING_TICKS);
            tick = 0;
        }
    }
}

/// The audio part of the input loop, every tick (NFR-LAT-004): envelope
/// records, shot decisions and snippets. False when the actor stopped.
async fn audio_step(
    state: &AppState,
    decider: &mut shot_decision::ShotDecider,
    snapshot: &session_actor::InputView,
    (active, selected): (bool, Option<&str>),
    forwarded: shot_decision::Forwarded,
) -> bool {
    // Envelope records go to the session store (FR-DATA-003). The
    // decider keeps a copy for the envelope windows (FR-SHOT-010).
    let envelope = state.audio.take_envelope();
    decider.observe_envelope(&envelope);
    if !decider
        .poll(state, snapshot, active, selected, forwarded)
        .await
    {
        return false;
    }
    // Snippets go to the session store (FR-SHOT-009).
    for (candidate_id, rate, pcm) in state.audio.take_snippets() {
        if state
            .commands
            .send(Command::AudioSnippet {
                candidate_id,
                rate,
                pcm,
            })
            .await
            .is_err()
        {
            return false;
        }
    }
    let envelope: Vec<_> = envelope
        .into_iter()
        .map(|entry| (state.audio.instant_at(entry.at_us), entry.record))
        .collect();
    envelope.is_empty()
        || state
            .commands
            .send(Command::AudioEnvelope(envelope))
            .await
            .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use session_actor::{run_actor, NewSessionSpec};

    /// NFR-REL-008: the change continues when the request ends early.
    #[tokio::test]
    async fn nfr_rel_008_a_camera_change_continues_when_the_client_leaves() {
        let (stored, mut answer) = tokio::sync::mpsc::unbounded_channel();
        let handler = move || {
            let stored = stored.clone();
            async move {
                tokio::time::sleep(std::time::Duration::from_millis(80)).await;
                let _ = stored.send(());
            }
        };
        let app = Router::new()
            .route("/camera", put(handler))
            .route_layer(axum::middleware::from_fn(change_task));
        let request = axum::http::Request::put("/camera")
            .body(Body::empty())
            .expect("request");
        let change = tower::ServiceExt::oneshot(app, request);
        let left = tokio::time::timeout(std::time::Duration::from_millis(10), change).await;
        assert!(left.is_err(), "the change ended too early");
        assert_eq!(answer.recv().await, Some(()));
    }

    /// Parses `valid`, then the same body with one more field. The first
    /// parse must pass and the second must fail.
    fn refuses_extra_field<T: serde::de::DeserializeOwned>(valid: &str) {
        assert!(
            serde_json::from_str::<T>(valid).is_ok(),
            "valid body: {valid}"
        );
        let extra = format!("{},\"unknown_field\":1}}", valid.trim_end_matches('}'));
        assert!(
            serde_json::from_str::<T>(&extra).is_err(),
            "extra field: {extra}"
        );
    }

    /// NFR-SEC-003, A10: a request body with an unknown field gives 400,
    /// so the station does not ignore a misspelled field.
    #[test]
    fn nfr_sec_003_request_bodies_refuse_unknown_fields() {
        refuses_extra_field::<data_api::RestoreRequest>(r#"{"name":"a.sqlite"}"#);
        refuses_extra_field::<data_api::DeleteRequest>(r#"{"confirm":"DELETE"}"#);
        refuses_extra_field::<equipment_api::CurrentRequest>(r#"{"id":"p1"}"#);
        refuses_extra_field::<session_api::CorrectShotRequest>(r#"{"x_mm":1.0,"y_mm":2.0}"#);
        refuses_extra_field::<session_api::NewSessionRequest>(r#"{"title":"T"}"#);
        refuses_extra_field::<session_api::ActionRequest>(r#"{"name":"sim.shot"}"#);
        refuses_extra_field::<zero::ZeroRequest>(
            r#"{"change":{"kind":"set","x_mm":0.0,"y_mm":0.0}}"#,
        );
        refuses_extra_field::<ThresholdRequest>(r#"{"threshold_dbfs":-20.0}"#);
        refuses_extra_field::<PresetRequest>(r#"{"preset":"standard"}"#);
        refuses_extra_field::<TraceSettingsRequest>(r#"{"outside_hold_ms":1500}"#);
        refuses_extra_field::<audio::AudioConfig>(r#"{"device_id":"auto"}"#);
        refuses_extra_field::<TeachRequest>(r#"{"fire_kind":"live"}"#);
        refuses_extra_field::<CameraControlRequest>(r#"{"value":1}"#);
        refuses_extra_field::<CameraSelectionRequest>(r#"{"device_id":"cam0"}"#);
        refuses_extra_field::<ScaleLockRequest>(r#"{"target_id":"t"}"#);
        refuses_extra_field::<ZeroCalibrationRequest>(
            r#"{"target_id":"t","zero_x_mm":0.0,"zero_y_mm":0.0}"#,
        );
    }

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
                    ..NewSessionSpec::default()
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
        audio.inject_candidate(-14.0, at);
        let state = AppState {
            sensors: Arc::default(),
            history: None,
            commands: commands.clone(),
            events,
            camera_settings: Arc::new(camera::CameraSettingsStore::with_audio_test_history(at)),
            app_settings: Arc::new(app_settings::AppSettingsStore::load_from(
                std::env::temp_dir().join(format!("oosst-test-{}.json", uuid::Uuid::now_v7())),
            )),
            audio: audio.clone(),
            stats: Arc::new(diagnostics::StationStats::new()),
            hub: hub::Hub::new(
                hub::HubConfig::default(),
                Arc::new(diagnostics::StationStats::new()),
            ),
            pairing: crate::pairing::Pairing::system(),
            network: network_api::NetworkState::local(),
            mode: hub_mode::StationMode::Station,
            stations: None,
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
        audio.inject_candidate(-14.0, Instant::now());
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
