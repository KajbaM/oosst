//! The start of the station, one step after the other. Each step needs the
//! result of the steps before it.

mod devices;
mod offline;
mod serve;
mod tasks;

use crate::{
    app_settings::AppSettingsStore, audio, audio_api::start_simulated_microphone, calibration_sync,
    cli, diagnostics, equipment_api, headless, history, hub, hub_collect, hub_discovery,
    hub_identity, hub_mode, hub_stations_api, library_lock, locations, log_file, network_api,
    pairing, permissions, recording, sensors, session_actor, sim, start_error_page, targets_api,
    task_guard, AppState,
};
use anyhow::Context;
use offline::Job;
use oosst_core::settings::Settings;
pub(crate) use serve::SHUTDOWN_TIMEOUT;
use std::{path::Path, sync::Arc};
use tokio::sync::{broadcast, mpsc};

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

/// Runs the command of the command line. `scratch` is the temporary folder
/// of a dataset run.
pub(crate) async fn station_main(scratch: Option<&locations::Scratch>) -> anyhow::Result<()> {
    #[cfg(windows)]
    raise_timer_resolution();
    let app_settings = load_settings(scratch);
    let defaults = app_settings.current();
    let Some((options, job)) = offline::command(defaults.station.open_browser)? else {
        return Ok(());
    };
    // Not for `--version` and the other commands without a station: a script
    // reads their output.
    let found = locations::current();
    tracing::info!(
        config = %found.config_dir.display(),
        library = %found.data_dir.display(),
        portable = found.portable,
        source = ?found.library_source,
        "storage locations"
    );
    // Only a station with clients opens the browser.
    let open_browser = options.open_browser && matches!(job, Job::Serve);
    // From here, a user without a terminal sees an error in the browser
    // (NFR-INST-011).
    start_error_page::want(open_browser);
    let library = history::default_path();
    let Some(library_lock) = lock_library(&library, open_browser).await? else {
        return Ok(());
    };
    // The log files are beside the library (FR-DATA-010). A dataset run has
    // no folder that stays.
    if scratch.is_none() {
        log_file::open(library.with_file_name(log_file::FOLDER));
    }
    let first_boot = provision(&options, &app_settings);
    let (commands, command_rx) = mpsc::channel(128);
    let (events, _) = broadcast::channel(2048);
    // The hub subscribes before any producer runs, so it sees every event.
    let stats = Arc::new(diagnostics::StationStats::with_first_boot(first_boot));
    let hub = hub::Hub::new(hub::HubConfig::from_settings(&defaults), Arc::clone(&stats));
    let guard = task_guard::TaskGuard::new(commands.clone(), events.clone(), Arc::clone(&stats));
    hub.start_pump(&guard, events.subscribe());
    let (history_store, history_writer) = history::HistoryStore::open(history::default_path())
        .map_err(|reason| history::repair::start_error(&history::default_path(), &reason))?;
    if let Some(hint) = permissions::linux()["hint"].as_str() {
        tracing::warn!(%hint, "device groups missing");
    }
    load_targets(&history_store);
    let actor = tokio::spawn(session_actor::run_actor_with_history(
        command_rx,
        events.clone(),
        Some(history_writer),
    ));

    let simulator = devices::simulator(&job, &options)?;
    let camera_settings =
        devices::camera_settings(&commands, &app_settings, simulator.as_ref()).await?;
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
    prepare_pairing(&state, options.headless, &start_settings);
    devices::publish_debug(&state);
    if let Err(error) = equipment_api::start(&state).await {
        tracing::warn!(%error, "current equipment profile not applied");
    }
    // The camera path uses the versions from now on (docs/16 §4.7a).
    if let Err(error) = calibration_sync::import(&state).await {
        tracing::warn!(%error, "camera calibrations not imported as versions");
    }
    // The camera images of a problem report do not stay (FR-DATA-011).
    recording::images::clean(&state);
    tasks::start(&guard, &state, simulator.is_some());
    match (job, simulator) {
        (Job::Replay(replay), Some(simulator)) => offline::replay(state, replay, simulator).await,
        (Job::RecordRaw(record), _) => {
            offline::record_raw(state, record, options.simulate.as_deref()).await
        }
        _ => {
            devices::start_sensors(&state, &start_settings.sensors).await?;
            serve::run(state, &options, &start_settings, library_lock, actor).await
        }
    }
}

/// Finds the folders of the station and reads its settings. The stored
/// settings give the start values of `station.port` and
/// `station.open_browser` (apply `restart`); the command line and the
/// environment win over them.
fn load_settings(scratch: Option<&locations::Scratch>) -> Arc<AppSettingsStore> {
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
    let app_settings = Arc::new(AppSettingsStore::load_in(&config_dir));
    let defaults = app_settings.current();
    let resolved = temporary.unwrap_or_else(|| locations::resolve(&inputs, &defaults.station));
    locations::init(resolved);
    app_settings
}

/// Only one station writes the library (NFR-REL-013, A5). `None`: a station
/// runs already, and the browser shows its page.
async fn lock_library(
    library: &Path,
    open_browser: bool,
) -> anyhow::Result<Option<library_lock::LibraryLock>> {
    match library_lock::acquire(library).await {
        library_lock::Start::Free(lock) => Ok(Some(lock)),
        library_lock::Start::Running(port) => {
            let url = format!("http://127.0.0.1:{port}/");
            let message = format!(
                "OOSST runs already at {url} with the library {}",
                library.display()
            );
            // A service or a script gets an error. A user gets the page.
            if !open_browser {
                anyhow::bail!(message);
            }
            if let Some(message) = library_lock::other_version(port).await {
                anyhow::bail!(message);
            }
            println!("{message}");
            cli::open_browser(&url).context("opening the browser")?;
            Ok(None)
        }
        library_lock::Start::Blocked => anyhow::bail!(
            "another OOSST program uses the library {} and does not answer. \
             Stop this program, then start OOSST again",
            library.display()
        ),
    }
}

/// A station without a screen turns LAN access and mDNS on at its first start
/// (NFR-INST-010). A failure is logged; the station still starts.
fn provision(options: &cli::Options, settings: &AppSettingsStore) -> Option<headless::FirstBoot> {
    if !options.headless {
        return None;
    }
    let result = headless::provision(settings, options.first_boot.as_deref());
    Some(result.unwrap_or_else(|error| {
        tracing::error!(%error, "headless provisioning failed");
        headless::FirstBoot::Refused { error }
    }))
}

/// Custom targets resolve like the built-in targets (FR-SCO-008). A read
/// error is visible in the log, and the built-in targets still work (A10).
fn load_targets(history: &history::HistoryStore) {
    match targets_api::load_registry(history) {
        Ok(count) => tracing::info!(count, "custom targets loaded"),
        Err(error) => tracing::error!(%error, "custom targets not loaded"),
    }
}

/// Loads the paired devices, and opens the owner claim of a `--headless`
/// station (FR-NET-003).
fn prepare_pairing(state: &AppState, headless: bool, settings: &Settings) {
    // Only a `--headless` station accepts an owner token (FR-NET-003).
    if headless {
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
    if headless {
        state
            .pairing
            .open_claim(headless::claim_window(settings.network.owner_claim_minutes));
    }
}
