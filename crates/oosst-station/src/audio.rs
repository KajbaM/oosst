//! Native microphone capture and the audio half of shot detection
//! (docs/09 §2–4, §8, FR-CAP-009/010, FR-SHOT-001…005/009/013).
//!
//! Threads (A4): the miniaudio callback only copies samples and the
//! period's host timestamp into lock-free queues (drop-oldest + counters).
//! A worker thread runs the core DSP (`oosst_core::audio::OnsetDetector`),
//! the clock model and the peak meters, and pushes candidates and snippets
//! into lock-free queues. Decisions (gates G1–G7) are made by
//! `shot_decision` on the async side, which records them here.
//!
//! Live settings: the worker reads `audio.*` from a shared settings
//! snapshot each block, so thresholds and the high-pass change without a
//! restart; only the device needs one.
//!
//! Device loss (FR-CAP-008, NFR-REL-003, docs/14 §10): the input is lost
//! when the audio library stops it, or when no audio arrives for
//! [`WATCHDOG`]. While capture is wanted, the station opens the input
//! again every second ([`AudioService::supervise`]), with the same
//! preference and fallback rules ([`input`]).

#[cfg(target_os = "linux")]
mod alsa_read;
mod callback_thread;
mod capture;
mod config;
#[cfg(any(windows, test))]
pub(crate) mod endpoint;
mod envelope_tail;
mod input;
mod lifecycle;
mod presence;
mod processor;
mod run;
mod snippets;
mod source;
mod status;
mod teach;
#[cfg(windows)]
mod windows_endpoint;

pub use self::config::AudioConfig;
pub use self::snippets::wav_pcm16;

use self::{
    capture::SNIPPET_PENDING,
    run::AudioRun,
    snippets::{SnippetData, SnippetPcm, StoredSnippet},
    teach::TeachRun,
};
use crossbeam_queue::ArrayQueue;
#[cfg(test)]
use oosst_core::audio::Features;
use oosst_core::audio::{fingerprint::Fingerprint, Candidate, FireKind, FireMode};
use oosst_core::settings::Settings;
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// One sound candidate waiting for its decision (docs/09 §5.2).
#[derive(Clone)]
pub struct SoundCandidate {
    /// Station-unique id (also the snippet id).
    pub id: u64,
    /// Onset in µs since the audio service epoch (G3 compares these).
    pub onset_us: i64,
    pub candidate: Candidate,
    run: Arc<AudioRun>,
}

impl SoundCandidate {
    pub fn is_active(&self) -> bool {
        self.run.running.load(Ordering::Acquire)
    }

    /// The id of the input that gave this sound. After a reconnect, the
    /// same microphone has the same id (FR-CAP-009). For the system default
    /// input it is the id of the microphone that the system uses, when it is
    /// known (FR-CAP-014).
    pub fn input_id(&self) -> Option<String> {
        let input = self
            .run
            .input
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let input = input.as_ref()?;
        let used = input["device"]["id"].as_str();
        used.or(input["id"].as_str()).map(str::to_owned)
    }
}

/// One `audio.env.v1` record from the worker: the time of the first
/// sample of its bin (µs after the station epoch) and the level.
#[derive(Clone, Copy, Debug)]
pub struct EnvelopeRecord {
    pub at_us: i64,
    pub record: oosst_core::stream::AudioEnvRecord,
}

/// Envelope records waiting for the session actor (5 s at 500 Hz).
pub(crate) const ENVELOPE_QUEUE: usize = 2_500;

/// Trigger decisions kept for the status and the candidate dots.
const RECENT_EVENTS: usize = 20;

pub struct AudioService {
    epoch: Instant,
    next_id: AtomicU64,
    settings: Arc<arc_swap::ArcSwap<Settings>>,
    last_event: RwLock<Value>,
    /// The latest trigger decisions, newest first (A10: rejected sounds
    /// are visible with their reason).
    recent_events: RwLock<VecDeque<Value>>,
    /// Decisions that the timeout forced (`DecisionTrigger::Timeout`).
    /// `replay` reports them (FR-DATA-009).
    timeout_decisions: AtomicU64,
    /// Candidates and envelope windows that the shot decider holds
    /// (the end of `replay`, FR-DATA-009).
    pending_decisions: AtomicU64,
    current: RwLock<Option<Arc<AudioRun>>>,
    worker: Mutex<Option<JoinHandle<()>>>,
    candidates: Arc<ArrayQueue<SoundCandidate>>,
    snippets_in: Arc<ArrayQueue<SnippetData>>,
    /// `audio.env.v1` records for the session store (FR-DATA-003).
    envelope: Arc<ArrayQueue<EnvelopeRecord>>,
    /// The `record-raw` tap of the DSP worker (FR-DATA-009), or none.
    pub recorder: Arc<arc_swap::ArcSwapOption<crate::recording::RecorderTap>>,
    /// The last 5 s of envelope records for the Microphone page
    /// (FR-SHOT-013). Only the input loop writes it, never the worker.
    envelope_tail: envelope_tail::EnvelopeTail,
    snippets: RwLock<VecDeque<StoredSnippet>>,
    decided: RwLock<VecDeque<(u64, bool)>>,
    snippets_evicted: AtomicU64,
    /// Kept snippets for the session store (drop-oldest, counted: A10).
    snippet_outbox: Mutex<VecDeque<SnippetPcm>>,
    snippet_outbox_dropped: AtomicU64,
    fingerprints: RwLock<BTreeMap<FireKind, Fingerprint>>,
    /// The keys of the stored `fingerprints_json` that are not a fire kind
    /// (`retired`, docs/16). A save keeps them.
    fingerprints_kept: RwLock<serde_json::Map<String, Value>>,
    /// The teach run, when one is active (FR-SHOT-005).
    teach: Mutex<Option<TeachRun>>,
    /// The fire mode of a live shot: from the gun type of the current
    /// equipment profile, else `air` (FR-SHOT-015).
    live_fire_mode: RwLock<FireMode>,
    /// The scenario devices of `--simulate` (FR-CAP-011).
    simulator: Option<Arc<crate::sim::SimDevices>>,
    /// Connection state of the microphone (FR-CAP-008).
    pub link: Arc<crate::device_link::DeviceLink>,
    /// The last error of the presence check (logged once per change).
    presence_error: Mutex<Option<String>>,
    /// When the presence check lists the inputs again.
    presence_pace: Mutex<presence::ListPace>,
    /// Identity of the selected camera, for the camera microphone
    /// preference (FR-CAP-009). The device watcher updates it.
    pub camera: Arc<arc_swap::ArcSwapOption<oosst_core::devices::identity::DeviceIdentity>>,
    /// The capture that the user started and did not stop. While it is
    /// set and capture does not run, [`Self::supervise`] opens the input
    /// again.
    wanted: Mutex<Option<AudioConfig>>,
    next_retry: Mutex<Instant>,
    /// A camera session opened the microphone, not the user (FR-CAP-009).
    for_session: AtomicBool,
    /// The user stopped the capture: a session does not open it again.
    stopped_by_user: AtomicBool,
}

impl AudioService {
    /// The service of simulator mode: the only input is the simulated
    /// microphone.
    pub fn with_simulator(simulator: Arc<crate::sim::SimDevices>) -> Self {
        Self {
            simulator: Some(simulator),
            ..Self::new()
        }
    }

    /// The audio inputs (`GET /api/v1/devices/audio`).
    pub fn devices(&self) -> Result<Value, String> {
        match &self.simulator {
            Some(_) => Ok(json!([{
                "id": crate::sim::MICROPHONE_ID,
                "name": crate::sim::MICROPHONE_NAME,
            }])),
            None => input::devices_json(self.camera.load().as_deref()),
        }
    }

    pub fn new() -> Self {
        Self {
            epoch: Instant::now(),
            next_id: AtomicU64::new(1),
            settings: Arc::new(arc_swap::ArcSwap::from_pointee(Settings::default())),
            current: RwLock::new(None),
            worker: Mutex::new(None),
            candidates: Arc::new(ArrayQueue::new(256)),
            snippets_in: Arc::new(ArrayQueue::new(SNIPPET_PENDING)),
            envelope: Arc::new(ArrayQueue::new(ENVELOPE_QUEUE)),
            recorder: Arc::new(arc_swap::ArcSwapOption::empty()),
            envelope_tail: envelope_tail::EnvelopeTail::default(),
            snippets: RwLock::new(VecDeque::new()),
            decided: RwLock::new(VecDeque::new()),
            snippets_evicted: AtomicU64::new(0),
            snippet_outbox: Mutex::new(VecDeque::new()),
            snippet_outbox_dropped: AtomicU64::new(0),
            last_event: RwLock::new(Value::Null),
            recent_events: RwLock::new(VecDeque::new()),
            timeout_decisions: AtomicU64::new(0),
            pending_decisions: AtomicU64::new(0),
            fingerprints: RwLock::new(BTreeMap::new()),
            fingerprints_kept: RwLock::new(serde_json::Map::new()),
            teach: Mutex::new(None),
            live_fire_mode: RwLock::new(FireMode::Air),
            simulator: None,
            link: Arc::new(crate::device_link::DeviceLink::default()),
            presence_error: Mutex::new(None),
            presence_pace: Mutex::default(),
            camera: Arc::new(arc_swap::ArcSwapOption::empty()),
            wanted: Mutex::new(None),
            next_retry: Mutex::new(Instant::now()),
            for_session: AtomicBool::new(false),
            stopped_by_user: AtomicBool::new(false),
        }
    }

    /// µs since the epoch of a station instant.
    pub fn us_since_epoch(&self, at: Instant) -> i64 {
        if at >= self.epoch {
            i64::try_from(at.duration_since(self.epoch).as_micros()).unwrap_or(i64::MAX)
        } else {
            -i64::try_from(self.epoch.duration_since(at).as_micros()).unwrap_or(i64::MAX)
        }
    }

    pub fn instant_at(&self, us: i64) -> Instant {
        if us >= 0 {
            self.epoch + Duration::from_micros(us as u64)
        } else {
            self.epoch
                .checked_sub(Duration::from_micros(us.unsigned_abs()))
                .unwrap_or(self.epoch)
        }
    }

    /// The live settings the worker and the decisions use.
    pub fn settings(&self) -> Arc<Settings> {
        self.settings.load_full()
    }

    /// Adopts a new settings snapshot (from the app settings store).
    pub fn apply_settings(&self, settings: Arc<Settings>) {
        if !Arc::ptr_eq(&self.settings.load(), &settings) {
            self.settings.store(settings);
        }
    }

    fn active_run(&self) -> Result<Arc<AudioRun>, String> {
        self.current
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .filter(|run| run.running.load(Ordering::Acquire))
            .map(Arc::clone)
            .ok_or_else(|| "Audio capture is not running".to_owned())
    }

    pub fn is_running(&self) -> bool {
        self.active_run().is_ok()
    }

    /// Changes the trigger level of the running capture without restarting
    /// it (FR-SHOT-013 calibration). The range is the schema's
    /// `audio.abs_threshold_db` (A3). The HTTP handler also persists it.
    pub fn set_threshold(&self, threshold_dbfs: f64) -> Result<(), String> {
        self.active_run()?;
        let next = self
            .settings()
            .apply_patch(&json!({"audio": {"abs_threshold_db": threshold_dbfs}}))
            .map_err(|error| error.to_string())?;
        self.apply_settings(Arc::new(next));
        Ok(())
    }

    /// Clears the peak-hold marker and the session maximum (docs/09 §9).
    pub fn reset_peak(&self) -> Result<(), String> {
        let run = self.active_run()?;
        run.max_peak.store(0, Ordering::Relaxed);
        run.peak_hold.store(0, Ordering::Relaxed);
        run.peak_resets.fetch_add(1, Ordering::Release);
        Ok(())
    }

    /// Takes the oldest sound for the shot decider. The sound counts as an
    /// open decision before it leaves the queue, so [`Self::caught_up`]
    /// sees it in each case. The decider sets its number of open decisions
    /// at the end of its step.
    pub fn pop_candidate(&self) -> Option<SoundCandidate> {
        if self.candidates.is_empty() {
            return None;
        }
        self.pending_decisions.fetch_max(1, Ordering::AcqRel);
        self.candidates.pop()
    }

    /// Installs a running capture without a device (tests).
    #[cfg(test)]
    pub fn start_test_capture(&self) {
        let mut run_slot = self.current.write().expect("audio");
        if run_slot
            .as_ref()
            .is_some_and(|run| run.running.load(Ordering::Acquire))
        {
            return;
        }
        *run_slot = Some(Arc::new(AudioRun::new(
            AudioConfig::default(),
            self.epoch,
            Arc::clone(&self.settings),
        )));
    }

    /// Replaces the running capture with a capture of the input `id`,
    /// without a device (tests).
    #[cfg(test)]
    pub fn change_test_input(&self, id: &str) {
        let run = AudioRun::new(
            AudioConfig::default(),
            self.epoch,
            Arc::clone(&self.settings),
        );
        *run.input.write().expect("input") = Some(json!({"id": id}));
        *self.current.write().expect("audio") = Some(Arc::new(run));
    }

    /// Queues a synthetic candidate with the given onset (tests).
    #[cfg(test)]
    pub fn inject_candidate(&self, peak_db: f64, onset_at: Instant) -> u64 {
        let mut run_slot = self.current.write().expect("audio");
        let run = run_slot
            .as_ref()
            .filter(|run| run.running.load(Ordering::Acquire))
            .map(Arc::clone)
            .unwrap_or_else(|| {
                Arc::new(AudioRun::new(
                    AudioConfig::default(),
                    self.epoch,
                    Arc::clone(&self.settings),
                ))
            });
        *run_slot = Some(Arc::clone(&run));
        drop(run_slot);
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut features = Features {
            peak_db,
            rise_ms: 0.2,
            decay_ms: 12.0,
            crest: 8.0,
            centroid_hz: 4000.0,
            zcr: 8.0,
            snr_db: peak_db + 70.0,
            ..Features::default()
        };
        features.bands_db = [Some(-25.0), Some(-12.0), Some(-6.0), Some(-5.0), Some(-5.0)];
        let candidate = Candidate {
            trigger_index: 0,
            onset_index: 0,
            peak_index: 0,
            noise_floor_db: Some(-70.0),
            threshold_db: -30.0,
            features,
        };
        assert!(self
            .candidates
            .push(SoundCandidate {
                id,
                onset_us: self.us_since_epoch(onset_at),
                candidate,
                run,
            })
            .is_ok());
        id
    }

    /// Records one decision (newest first) and applies the snippet policy.
    pub fn record_event(&self, event: Value) {
        if let (Some(id), Some(accepted)) = (event["id"].as_u64(), event["accepted"].as_bool()) {
            self.mark_decided(id, accepted);
        }
        if event["timing"] == "timeout" {
            self.timeout_decisions.fetch_add(1, Ordering::Relaxed);
        }
        {
            let mut recent = self
                .recent_events
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            recent.push_front(event.clone());
            recent.truncate(RECENT_EVENTS);
        }
        *self
            .last_event
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = event;
    }

    /// The shot decider sets the number of candidates and envelope windows
    /// that it holds.
    pub fn set_pending_decisions(&self, pending: u64) {
        self.pending_decisions.store(pending, Ordering::Release);
    }

    /// The sounds without a decision: in the queue and at the decider.
    pub fn open_decisions(&self) -> u64 {
        self.candidates.len() as u64 + self.pending_decisions.load(Ordering::Acquire)
    }

    /// True when the DSP worker has handled every captured sample and the
    /// shot decider holds no candidate (the end of `replay`, FR-DATA-009).
    pub fn caught_up(&self) -> bool {
        let handled = self
            .current
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .is_some_and(|run| {
                run.processed.load(Ordering::Acquire) + run.dropped.load(Ordering::Relaxed)
                    >= run.captured.load(Ordering::Acquire)
            });
        handled && self.open_decisions() == 0
    }

    /// The captured samples that wait for the DSP worker. The handled count
    /// is read first, so the result is never too small. `None` while no
    /// input runs.
    pub fn backlog_samples(&self) -> Option<u64> {
        let current = self
            .current
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let run = current.as_ref()?;
        let handled = run.processed.load(Ordering::Acquire) + run.dropped.load(Ordering::Relaxed);
        Some(run.captured.load(Ordering::Acquire).saturating_sub(handled))
    }

    /// The decisions that the timeout forced since the start (FR-DATA-009).
    pub fn timeout_decisions(&self) -> u64 {
        self.timeout_decisions.load(Ordering::Relaxed)
    }

    /// Sets the fire mode of a live shot from the gun type of the current
    /// equipment profile (FR-SHOT-015, FR-PRO-002).
    pub fn set_live_fire_mode(&self, mode: FireMode) {
        *self
            .live_fire_mode
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = mode;
    }

    /// The fire mode of a live shot (FR-SHOT-015).
    pub fn live_fire_mode(&self) -> FireMode {
        *self
            .live_fire_mode
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The `audio.env.v1` records since the last call (FR-DATA-003). The
    /// live envelope tail keeps a copy (FR-SHOT-013).
    pub fn take_envelope(&self) -> Vec<EnvelopeRecord> {
        let records: Vec<_> = std::iter::from_fn(|| self.envelope.pop()).collect();
        self.envelope_tail.extend(&records);
        records
    }

    /// The live envelope records after `since_us` as dBFS
    /// (`GET /api/v1/audio/envelope`, FR-SHOT-013).
    pub fn envelope_json(&self, since_us: Option<i64>) -> Value {
        self.envelope_tail.json(since_us)
    }
}

#[cfg(test)]
#[path = "audio_tests.rs"]
mod tests;
