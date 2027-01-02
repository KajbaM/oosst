//! The tasks that run until the station stops.

use crate::{
    data_api, device_watch, history_changes, hole_watch, hub_mode, inputs::run_inputs, keep_awake,
    perf, task_guard::TaskGuard, AppState,
};

/// Starts the tasks of this mode. `simulated`: the devices are simulated.
pub(super) fn start(guard: &TaskGuard, state: &AppState, simulated: bool) {
    // The daily backup keeps `storage.backups_keep` automatic backups.
    let of = state.clone();
    guard.run("daily backup", move || data_api::run_daily(of.clone()));
    let of = state.clone();
    guard.run("history changes", move || history_changes::run(of.clone()));
    // The hub starts no capture task (FR-HUB-001).
    for task in state.mode.tasks() {
        match task {
            hub_mode::Task::Inputs => {
                // Simulated devices do not use the requests to the desktop,
                // which are limited (NFR-PERF-011).
                #[cfg(target_os = "linux")]
                if !simulated {
                    crate::realtime_kit::start();
                }
                let of = state.clone();
                guard.run_always("camera and sound input", move || run_inputs(of.clone()));
            }
            hub_mode::Task::DeviceWatch => device_watch::start(guard, state),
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
            hub_mode::Task::KeepAwake if !simulated => {
                let hub = state.hub.clone();
                guard.run("keep awake", move || keep_awake::run(hub.clone()));
            }
            hub_mode::Task::KeepAwake => {}
        }
    }
}
