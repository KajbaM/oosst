//! Open, stop and loss of the input (FR-CAP-008, FR-CAP-009).

use super::{
    capture::{capture, without_panic, WorkerQueues},
    config::AudioConfig,
    input, presence,
    run::{device_stopped, AudioRun},
    AudioService,
};
use oosst_core::devices::identity::{match_identity, IdentityMatch, MicChoice, MicSelection};
use oosst_core::settings::Settings;
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The wait between two open attempts while the input is lost.
pub(super) const RETRY_INTERVAL: Duration = Duration::from_secs(1);

/// Who opens the input.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Opener {
    /// A start of the user. It clears the shown sound events.
    User,
    /// The supervisor, for the capture in `wanted` that does not run.
    Retry,
    /// The supervisor, for the camera microphone in place of the input that
    /// runs.
    Replace,
}

impl AudioService {
    /// Checks that the selected microphone is connected, without opening it,
    /// and sets the presence of the device link (FR-EXT-002, FR-CAP-008).
    /// So a missing microphone shows also when no capture runs. A failed
    /// device listing leaves the presence as it is and is logged once.
    /// Without a change of the sound cards, not each call lists the inputs
    /// ([`presence::ListPace`]).
    pub fn check_presence(&self) {
        let selected = self
            .settings()
            .audio
            .device_id
            .clone()
            .unwrap_or_else(|| "auto".to_owned());
        let result = match &self.simulator {
            Some(simulator) => Ok((
                crate::sim::MICROPHONE_ID.to_owned(),
                simulator.microphone_connected(),
            )),
            None => {
                self.follow_selection(&selected);
                let camera = self.camera.load();
                let run = self.active_run().ok();
                let source = run.as_ref().and_then(|run| run.source());
                let key = presence::sound_cards().map(|cards| {
                    format!("{selected}\n{:?}\n{source:?}\n{cards}", camera.as_deref())
                });
                let due = self
                    .presence_pace
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .due(key, Instant::now());
                if !due {
                    return;
                }
                input::choice(&selected, camera.as_deref()).map(|(choice, listed)| {
                    if let Some(run) = &run {
                        if let Err(reason) = run.name_default_input(&listed) {
                            device_stopped(run, reason);
                        }
                    }
                    self.reopen_for_camera_microphone(&selected, &choice);
                    (selected, choice != MicChoice::Missing)
                })
            }
        };
        let mut last = self
            .presence_error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match result {
            Ok((id, present)) => {
                *last = None;
                self.link.set_present(Some(&id), present);
            }
            Err(error) => {
                if last.as_deref() != Some(error.as_str()) {
                    tracing::warn!(%error, "Could not list the audio inputs");
                }
                *last = Some(error);
            }
        }
    }

    /// Opens the selected input in place of the input of the wanted capture
    /// when the setting `audio.device_id` changed (FR-CAP-009): another
    /// equipment profile became current, or a client changed the setting.
    /// A lost input is replaced too, because the user selected another one.
    pub(super) fn follow_selection(&self, selected: &str) {
        let config = {
            let mut wanted = self
                .wanted
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let Some(current) = wanted.as_ref() else {
                return;
            };
            let of = |id| MicSelection::parse(Some(id));
            if of(current.device_id.as_str()) == of(selected) {
                return;
            }
            tracing::info!(
                former = current.device_id,
                selection = selected,
                "Microphone selection changed: opening the selected input"
            );
            let config = AudioConfig::from_settings(selected, &self.settings());
            *wanted = Some(config.clone());
            config
        };
        if let Err(error) = self.start_run(config, Opener::Replace) {
            self.link.lost(selected, &error, None);
        }
    }

    /// Opens the input that `auto` selects now, when this is not the
    /// running input (FR-CAP-009, `auto_reopens`): the camera microphone was
    /// plugged in after the capture started or came back after an unplug, or
    /// the user selected another camera.
    pub(super) fn reopen_for_camera_microphone(&self, selected: &str, choice: &MicChoice) {
        let Ok(run) = self.active_run() else {
            return;
        };
        let running = *run
            .input_reason
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(running) = running else {
            return;
        };
        let camera_changed = match (run.camera.as_deref(), self.camera.load().as_deref()) {
            (Some(opened), Some(now)) => {
                match_identity(opened, std::slice::from_ref(now)) == IdentityMatch::None
            }
            _ => false,
        };
        if !oosst_core::devices::identity::auto_reopens(
            MicSelection::parse(Some(selected)),
            running,
            camera_changed,
            choice,
        ) {
            return;
        }
        let Some(config) = self
            .wanted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
        else {
            return;
        };
        tracing::info!(
            selection = selected,
            ?choice,
            "The automatic selection changed: opening the selected input"
        );
        if let Err(error) = self.start_run(config.clone(), Opener::Replace) {
            self.link.lost(&config.device_id, &error, None);
        }
    }

    /// A camera session wants the microphone, as it wants the camera
    /// (FR-CAP-009). When no capture runs, the supervisor opens the selected
    /// input within 250 ms, and each second after a failure (FR-CAP-008). It
    /// does nothing after the user stopped the capture. Cheap: the input
    /// loop calls it each tick.
    pub fn want_for_session(&self) {
        if self.is_running() || self.stopped_by_user.load(Ordering::Relaxed) {
            return;
        }
        let mut wanted = self
            .wanted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // A stop of the user sets the flag before it takes this lock.
        if wanted.is_some() || self.stopped_by_user.load(Ordering::Relaxed) {
            return;
        }
        let settings = self.settings();
        let device_id = match &self.simulator {
            Some(_) => crate::sim::MICROPHONE_ID,
            None => settings.audio.device_id.as_deref().unwrap_or("auto"),
        };
        *wanted = Some(AudioConfig::from_settings(device_id, &settings));
        self.for_session.store(true, Ordering::Relaxed);
        *self
            .next_retry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Instant::now();
    }

    /// No camera session runs. A microphone that a session wanted and that
    /// did not open is not wanted any more, as a lost camera. A capture that
    /// runs continues.
    pub fn release_session(&self) {
        if self.is_running() || !self.for_session.swap(false, Ordering::Relaxed) {
            return;
        }
        *self
            .wanted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        self.link.idle();
    }

    /// The user stops the capture. A session does not open it again until
    /// the user starts it.
    pub fn stop_by_user(&self) {
        self.stopped_by_user.store(true, Ordering::Relaxed);
        self.stop();
    }

    pub fn stop(&self) {
        *self
            .wanted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        let mut worker = self
            .worker
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.stop_worker(&mut worker);
        self.envelope_tail.clear();
        self.link.idle();
    }

    /// True when capture is wanted, does not run, and the next retry is
    /// due. Cheap: the caller polls it.
    pub fn needs_restart(&self) -> bool {
        self.wanted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
            && !self.is_running()
            && Instant::now()
                >= *self
                    .next_retry
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Opens the wanted input again after a loss (FR-CAP-008). Blocks for
    /// the open; call it from a blocking task. A failed open is a retry of
    /// the loss; the next attempt is 1 s later.
    pub fn supervise(&self) {
        if !self.needs_restart() {
            return;
        }
        let Some(config) = self
            .wanted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
        else {
            return;
        };
        *self
            .next_retry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Instant::now() + RETRY_INTERVAL;
        if let Err(error) = self.start_run(config.clone(), Opener::Retry) {
            self.link.lost(&config.device_id, &error, None);
        }
    }

    pub(super) fn stop_worker(&self, worker: &mut Option<JoinHandle<()>>) {
        if let Some(run) = self
            .current
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
        {
            run.running.store(false, Ordering::Release);
        }
        if let Some(worker) = worker.take() {
            let _ = worker.join();
        }
        while self.candidates.pop().is_some() {}
    }

    /// Starts capture. `settings` must already contain the config's
    /// numeric fields (see [`AudioConfig::settings_patch`]). The station
    /// keeps the capture running: it opens the input again after a loss
    /// until [`Self::stop`].
    pub fn start(&self, config: AudioConfig, settings: Arc<Settings>) -> Result<(), String> {
        config.settings_patch()?;
        self.apply_settings(settings);
        self.stopped_by_user.store(false, Ordering::Relaxed);
        // After an error, a capture that a session wants is still for the
        // session only.
        self.start_run(config, Opener::User)
    }

    /// Opens the input. It does nothing when a stop or another start came
    /// after the decision to open. A stop changes `wanted` and
    /// `stopped_by_user` before it takes the worker lock, so either this
    /// check sees the stop, or the stop waits for the open and closes the
    /// input. A start of the user changes `wanted` under the worker lock, so
    /// the supervisor does not replace the new input with the old one.
    pub(super) fn start_run(&self, config: AudioConfig, opener: Opener) -> Result<(), String> {
        let mut worker = self
            .worker
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let still_wanted = || {
            let wanted = self
                .wanted
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            wanted.as_ref() == Some(&config)
        };
        let current = match opener {
            Opener::User => !self.stopped_by_user.load(Ordering::Relaxed),
            Opener::Retry => still_wanted() && !self.is_running(),
            Opener::Replace => still_wanted(),
        };
        if !current {
            return Ok(());
        }
        self.open(config.clone(), opener, &mut worker)?;
        if opener == Opener::User {
            let mut wanted = self
                .wanted
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !self.stopped_by_user.load(Ordering::Relaxed) {
                *wanted = Some(config);
                self.for_session.store(false, Ordering::Relaxed);
            }
        }
        Ok(())
    }

    /// Stops the worker and starts a new one for `config`.
    pub(super) fn open(
        &self,
        config: AudioConfig,
        opener: Opener,
        worker: &mut Option<JoinHandle<()>>,
    ) -> Result<(), String> {
        self.stop_worker(worker);
        self.envelope_tail.clear();
        if opener == Opener::User {
            *self
                .last_event
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Value::Null;
            self.recent_events
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clear();
        }
        let camera = self.camera.load_full();
        // The microphone that comes after a loss can be another one
        // (FR-CAP-014).
        let first_used = match opener {
            Opener::Retry => self
                .current
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .as_ref()
                .map(|run| run.first_used.clone())
                .unwrap_or_default(),
            Opener::User | Opener::Replace => std::sync::OnceLock::new(),
        };
        let run = Arc::new(AudioRun {
            camera: camera.clone(),
            first_used,
            ..AudioRun::new(config, self.epoch, Arc::clone(&self.settings))
        });
        *self
            .current
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::clone(&run));
        let queues = WorkerQueues {
            candidates: Arc::clone(&self.candidates),
            snippets: Arc::clone(&self.snippets_in),
            envelope: Arc::clone(&self.envelope),
            recorder: Arc::clone(&self.recorder),
        };
        let ids = Arc::new(AtomicU64::new(
            self.next_id.fetch_add(1 << 32, Ordering::Relaxed),
        ));
        let (ready, result) = std::sync::mpsc::sync_channel(1);
        let simulator = self.simulator.clone();
        let link = Arc::clone(&self.link);
        let spawned = std::thread::Builder::new()
            .name("audio-worker".to_owned())
            .spawn(move || {
                crate::thread_priority::raise(crate::thread_priority::Class::Critical);
                let result = without_panic(|| {
                    capture(
                        &run,
                        &queues,
                        &ids,
                        &ready,
                        simulator,
                        camera.as_deref(),
                        &link,
                    )
                });
                // `capture` reports a loss after the open itself
                // (`end_capture`, FR-CAP-008).
                if let Err(error) = result {
                    run.running.store(false, Ordering::Release);
                    *run.error
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(error.clone());
                    let _ = ready.try_send(Err(error));
                }
            })
            .map_err(|error| format!("Could not start the audio worker: {error}"))?;
        crate::thread_priority::raise_started(&spawned, crate::thread_priority::Class::Critical);
        *worker = Some(spawned);
        result
            .recv_timeout(Duration::from_secs(10))
            .map_err(|error| error.to_string())?
    }
}
