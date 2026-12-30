//! The devices at the start: the simulator, and the settings that the session
//! actor needs of them.

use super::offline::Job;
use crate::{
    access, app_settings::AppSettingsStore, camera, cli, hub, logging,
    settings_api::gap_break_override, sim, AppState, Command, ServerEvent,
};
use anyhow::Context;
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};

/// Simulator mode replaces both devices (FR-CAP-011, docs/19 §4).
pub(super) fn simulator(
    job: &Job,
    options: &cli::Options,
) -> anyhow::Result<Option<Arc<sim::SimDevices>>> {
    // `replay` plays a dataset through the simulated devices (FR-DATA-009).
    if let Job::Replay(replay) = job {
        let simulator =
            sim::SimDevices::from_dataset(&replay.folder).map_err(anyhow::Error::msg)?;
        println!("OOSST replay: dataset {}", replay.folder.display());
        return Ok(Some(simulator));
    }
    let Some(path) = &options.simulate else {
        return Ok(None);
    };
    // `record-raw --simulate` records in the record mode: the
    // simulated devices lose no data (FR-DATA-009). A live session
    // keeps the real-time behaviour (FR-CAP-011, A4).
    let simulator = if matches!(job, Job::RecordRaw(_)) {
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
    Ok(Some(simulator))
}

/// Opens the camera settings and gives the session actor the simulator and
/// its start settings.
pub(super) async fn camera_settings(
    commands: &mpsc::Sender<Command>,
    app_settings: &AppSettingsStore,
    simulator: Option<&Arc<sim::SimDevices>>,
) -> anyhow::Result<Arc<camera::CameraSettingsStore>> {
    if let Some(simulator) = simulator {
        commands
            .send(Command::Simulator(Arc::clone(simulator)))
            .await
            .map_err(|_| anyhow::anyhow!("The session actor stopped"))?;
    }
    let camera_settings = Arc::new(match simulator {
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
    Ok(camera_settings)
}

/// Gives the debug pictures of the vision thread to the clients
/// (FR-DET-012).
pub(super) fn publish_debug(state: &AppState) {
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
                audience: access::Class::Public,
                text: None,
                frame: None,
                session_id: None,
            });
        }));
}

/// Gives the sensors to the session actor and opens the selected ones when
/// `sensors.enabled` is true (FR-SEN-002). The offline commands and the hub
/// use no sensor.
pub(super) async fn start_sensors(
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
