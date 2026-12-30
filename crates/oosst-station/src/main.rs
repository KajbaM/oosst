use anyhow::Context;
use axum::{extract::State, Json};
use serde::Serialize;
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::{broadcast, mpsc, oneshot},
    time,
};

mod about_api;
mod access;
mod advertise;
mod app_settings;
mod archive_api;
mod audio;
mod audio_api;
mod calibration_api;
mod calibration_sync;
mod camera;
mod camera_api;
mod camera_opener;
mod cli;
mod comparisons_api;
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
mod history_api;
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
mod images_api;
mod inputs;
mod json_body;
mod keep_awake;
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
#[cfg(target_os = "linux")]
mod realtime_kit;
mod recording;
mod router;
mod security;
mod sensors;
mod session_actor;
mod session_api;
mod session_shooter;
mod sessions_api;
mod settings_api;
mod settings_transfer;
mod shooters_api;
mod shot_decision;
mod sim;
mod sleep_clock;
mod sources;
mod start_error_page;
mod station_platform;
mod stop_request;
mod stored_file;
mod target_registry;
mod targets_api;
mod task_guard;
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

use advertise::{advertise, stop_advertisement, watch_lane};
use audio_api::start_simulated_microphone;
use inputs::run_inputs;
use router::router;
pub(crate) use session_actor::{Command, ShotView, Snapshot};
use settings_api::gap_break_override;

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

fn main() -> std::process::ExitCode {
    // The drop at the end writes the last lines to the log files.
    let _log = logging::init();
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            // The text comes before the page, which can wait for the user.
            eprintln!("Error: {error:?}");
            start_error_page::show(&error);
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> anyhow::Result<()> {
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
    let exe_dir = locations::program_file()
        .ok()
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
        // FR-DATA-012: no station starts.
        Ok(cli::Parsed::CheckImages(check)) => {
            let report = camera::check_images::run(&check.folder, check.out.as_deref())
                .map_err(anyhow::Error::msg)?;
            print!("{report}");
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
    // From here, a user without a terminal sees an error in the browser
    // (NFR-INST-011).
    start_error_page::want(options.open_browser && record.is_none() && replay.is_none());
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
            if let Some(message) = library_lock::other_version(port).await {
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
    let guard = task_guard::TaskGuard::new(commands.clone(), events.clone(), Arc::clone(&stats));
    hub.start_pump(&guard, events.subscribe());
    let (history_store, history_writer) = history::HistoryStore::open(history::default_path())
        .map_err(|reason| history::repair::start_error(&history::default_path(), &reason))?;
    // Custom targets resolve like built-ins (FR-SCO-008); a read error is
    // visible in the log and the built-ins still work (A10).
    if let Some(hint) = permissions::linux()["hint"].as_str() {
        tracing::warn!(%hint, "device groups missing");
    }
    match targets_api::load_registry(&history_store) {
        Ok(count) => tracing::info!(count, "custom targets loaded"),
        Err(error) => tracing::error!(%error, "custom targets not loaded"),
    }
    let actor = tokio::spawn(session_actor::run_actor_with_history(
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
        hub_identity::watch(&guard, discovery);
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
        hub_collect::watch(&guard, &state, discovery);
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
    // The camera images of a problem report do not stay (FR-DATA-011).
    recording::images::clean(&state);
    // The daily backup keeps `storage.backups_keep` automatic backups.
    let of = state.clone();
    guard.run("daily backup", move || data_api::run_daily(of.clone()));
    // The hub starts no capture task (FR-HUB-001).
    for task in state.mode.tasks() {
        match task {
            hub_mode::Task::Inputs => {
                // Simulated devices do not use the requests to the desktop,
                // which are limited (NFR-PERF-011).
                #[cfg(target_os = "linux")]
                if simulator.is_none() {
                    realtime_kit::start();
                }
                let of = state.clone();
                guard.run_always("camera and sound input", move || run_inputs(of.clone()));
            }
            hub_mode::Task::DeviceWatch => device_watch::start(&guard, &state),
            hub_mode::Task::Perf => {
                let of = state.clone();
                guard.run("performance values", move || {
                    perf::run(of.clone(), perf::PERIOD)
                });
            }
            hub_mode::Task::HoleWatch => {
                let of = state.clone();
                guard.run("hole detection", move || hole_watch::run(of.clone()));
            }
            // With simulated devices nobody shoots, so the computer can go
            // to sleep.
            hub_mode::Task::KeepAwake if simulator.is_none() => {
                let hub = state.hub.clone();
                guard.run("keep awake", move || keep_awake::run(hub.clone()));
            }
            hub_mode::Task::KeepAwake => {}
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
    let ports = cli::candidate_ports(options.port, defaults.station.port);
    let listener = network::bind(lan_enabled, ports.iter().copied())
        .await
        .map_err(|error| anyhow::anyhow!(network::no_port(&ports, &error)))?;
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
             Turn it on in Settings → Station → Network, then start OOSST again."
        );
    }
    let quit = Arc::new(tokio::sync::Notify::new());
    let commands = state.commands.clone();
    let tray_inputs = tray::Inputs {
        hub: state.hub.clone(),
        camera: Arc::clone(&state.camera_settings),
        stations: state.stations.clone(),
        url: url.clone(),
        quit: Arc::clone(&quit),
    };
    let per_address = match state.mode {
        hub_mode::StationMode::Station => connections::PER_ADDRESS,
        hub_mode::StationMode::Hub => connections::HUB_PER_ADDRESS,
    };
    let listener = connections::Connections::new(listener, per_address, Arc::clone(&state.stats));
    let app = router(state, policy);
    start_error_page::want(false);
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
        error = task_guard::actor_end(actor) => {
            stop_advertisement(&advertisement).await;
            return Err(error);
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        audio_api::{PresetRequest, TeachRequest, ThresholdRequest},
        camera_api::{
            CameraControlRequest, CameraSelectionRequest, ScaleLockRequest, ZeroCalibrationRequest,
        },
        router::change_task,
        settings_api::TraceSettingsRequest,
    };
    use axum::{body::Body, routing::put, Router};
    use session_actor::{run_actor, NewSessionSpec};
    use std::time::Instant;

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
        refuses_extra_field::<audio_api::StartRequest>(r#"{"device_id":"auto"}"#);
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
