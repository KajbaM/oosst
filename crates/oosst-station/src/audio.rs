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
#[cfg(any(windows, test))]
pub(crate) mod endpoint;
mod envelope_tail;
mod input;
mod presence;
#[cfg(windows)]
mod windows_endpoint;

use crossbeam_queue::ArrayQueue;
use miniaudio::{Context, Device, DeviceConfig, DeviceType, Format};
use oosst_core::audio::{
    channels::ChannelSelector, classify_candidate, clock::ClockStats, fingerprint::Fingerprint,
    onset::DetectorStats, peak_dbfs, AudioClock, Candidate, Features, FireKind, FireMode, Label,
    OnsetConfig, OnsetDetector, PeakHold, SnippetStatus, TaughtFingerprints, ThresholdSettings,
    PEAK_HOLD_WINDOW_US,
};
use oosst_core::devices::identity::{match_identity, IdentityMatch, MicChoice, MicSelection};
use oosst_core::settings::{SaveSnippets, Settings};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{
        atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering},
        Arc, Mutex, RwLock,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// No audio for this time means that the input is lost. Periods are at
/// most about 20 ms, so this detects a loss within 1 s (NFR-REL-003).
pub const WATCHDOG: Duration = Duration::from_millis(500);
/// The longest wait for the first audio after an open.
const FIRST_AUDIO_TIMEOUT: Duration = Duration::from_millis(1500);
/// The wait between two open attempts while the input is lost.
const RETRY_INTERVAL: Duration = Duration::from_secs(1);

/// The error of a capture that ended with a panic of the DSP worker.
const WORKER_FAULT: &str = "Microphone lost: the audio worker stopped after an internal error";

/// `POST /api/v1/audio/start` body. The three numeric fields are written
/// through to the settings (`audio.abs_threshold_db`, `audio.refractory_ms`,
/// `av_offset_us`), so the schema stays the single source (A3).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct AudioConfig {
    pub device_id: String,
    pub threshold_dbfs: f64,
    pub refractory_ms: u32,
    pub av_offset_ms: f64,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self::from_settings("auto", &Settings::default())
    }
}

impl AudioConfig {
    pub(crate) fn from_settings(device_id: &str, settings: &Settings) -> Self {
        Self {
            device_id: device_id.to_owned(),
            threshold_dbfs: settings.audio.abs_threshold_db,
            refractory_ms: settings.audio.refractory_ms,
            av_offset_ms: f64::from(settings.av_offset_us) / 1000.0,
        }
    }

    /// The settings patch of the start request's numeric fields.
    pub fn settings_patch(&self) -> Result<Value, String> {
        ThresholdSettings {
            threshold_dbfs: self.threshold_dbfs,
            refractory_ms: self.refractory_ms,
        }
        .validate()?;
        if !self.av_offset_ms.is_finite() || !(-200.0..=200.0).contains(&self.av_offset_ms) {
            return Err("A/V offset must be between -200 and 200 ms".to_owned());
        }
        let mut patch = json!({
            "audio": {"abs_threshold_db": self.threshold_dbfs, "refractory_ms": self.refractory_ms},
            "av_offset_us": libm::round(self.av_offset_ms * 1000.0) as i64,
        });
        // The selected input is remembered across restarts (FR-CAP-009).
        // `auto` is the schema default `null`. The simulated microphone is
        // never stored, so a simulator run does not change the saved input.
        match self.device_id.as_str() {
            crate::sim::MICROPHONE_ID => {}
            "auto" | "" => patch["audio"]["device_id"] = Value::Null,
            id => patch["audio"]["device_id"] = json!(id),
        }
        Ok(patch)
    }
}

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
    /// same microphone has the same id (FR-CAP-009).
    pub fn input_id(&self) -> Option<String> {
        let input = self
            .run
            .input
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        input.as_ref()?["id"].as_str().map(str::to_owned)
    }
}

struct AudioSample {
    value: f32,
    index: u64,
}

/// One `audio.env.v1` record from the worker: the time of the first
/// sample of its bin (µs after the station epoch) and the level.
#[derive(Clone, Copy, Debug)]
pub struct EnvelopeRecord {
    pub at_us: i64,
    pub record: oosst_core::stream::AudioEnvRecord,
}

/// Envelope records waiting for the session actor (5 s at 500 Hz).
const ENVELOPE_QUEUE: usize = 2_500;

/// A finished snippet from the worker (docs/09 §8).
struct SnippetData {
    id: u64,
    rate: u32,
    pcm: Vec<i16>,
}

/// In-memory snippet ring entry, kept until persistence exists (FR-SHOT-009).
struct StoredSnippet {
    id: u64,
    rate: u32,
    pcm: Arc<Vec<i16>>,
    accepted: Option<bool>,
}

/// Snippets kept in memory (≈ 1.8 MB at 48 kHz).
const SNIPPET_RING: usize = 32;
/// Snippets waiting for the session actor to store them (FR-SHOT-009).
const SNIPPET_OUTBOX: usize = 64;

/// A kept snippet: candidate id, sample rate, PCM16 samples.
pub type SnippetPcm = (u64, u32, Arc<Vec<i16>>);
/// Snippet requests the worker tracks at once.
const SNIPPET_PENDING: usize = 16;
/// Decided events remembered for snippets that complete later.
const DECIDED_MEMORY: usize = 64;
/// A teach run trains from its last samples (FR-SHOT-005, docs/09 §5.1).
const TEACH_SAMPLES: usize = oosst_core::audio::fingerprint::MAX_TRAINING_SHOTS;
/// The samples that "Save" of a teach run needs.
const TEACH_MIN_SAMPLES: usize = oosst_core::audio::fingerprint::MIN_TRAINING_SHOTS;

/// A teach run (FR-SHOT-005): the candidates that pass G2 and G3 are the
/// samples of one fire kind, also outside a session.
struct TeachRun {
    fire_kind: FireKind,
    /// The newest samples, oldest first.
    samples: VecDeque<Features>,
    /// The onset of the last sample: a sample needs `audio.refractory_ms`
    /// after it, as G3 does after an accepted shot.
    last_onset_us: Option<i64>,
}

struct AudioRun {
    config: AudioConfig,
    /// Station clock zero of `onset_us` (shared by all runs).
    epoch: Instant,
    settings: Arc<arc_swap::ArcSwap<Settings>>,
    running: AtomicBool,
    sample_rate: AtomicU32,
    captured: AtomicU64,
    dropped: AtomicU64,
    /// Samples that the DSP worker handled (the end of `replay`,
    /// FR-DATA-009).
    processed: AtomicU64,
    period_drops: AtomicU64,
    candidates: AtomicU64,
    event_overruns: AtomicU64,
    snippet_drops: AtomicU64,
    /// Envelope records lost in a full queue (A10).
    envelope_drops: AtomicU64,
    peak: AtomicU32,
    last_trigger: AtomicU32,
    /// Largest |sample| within `PEAK_HOLD_WINDOW_US` (f32 bits).
    peak_hold: AtomicU32,
    /// Largest |sample| since capture start or the last reset (f32 bits).
    /// Non-negative f32 bit patterns order like their values, so
    /// `fetch_max` on the bits is a lock-free float maximum.
    max_peak: AtomicU32,
    /// Incremented by a reset request; the worker clears its hold window
    /// when it sees a new value.
    peak_resets: AtomicU64,
    /// Noise floor and effective trigger level, dBFS (f64 bits; NaN =
    /// unknown).
    noise_floor: AtomicU64,
    trigger_level: AtomicU64,
    /// Latest clock and detector diagnostics (copied once per block).
    clock: arc_swap::ArcSwap<ClockStats>,
    detector: arc_swap::ArcSwap<DetectorStats>,
    error: RwLock<Option<String>>,
    /// The input that was opened and why (FR-CAP-009).
    input: RwLock<Option<Value>>,
    /// Why the native input was opened; `None` for the simulator.
    input_reason: RwLock<Option<oosst_core::devices::identity::MicReason>>,
    /// The selected camera at the open, for `auto` (FR-CAP-009).
    camera: Option<Arc<oosst_core::devices::identity::DeviceIdentity>>,
    /// True after the input opened and capture started.
    opened: AtomicBool,
    /// µs after `epoch` of the newest audio (for the detection time).
    last_data_us: AtomicI64,
    /// Channels of the opened input and the channel that `audio.channel_mode`
    /// `max` uses (docs/09 §2). The simulated microphone has 1 channel.
    input_channels: AtomicU32,
    selected_channel: AtomicU32,
    /// A test sets it to stop the worker with a panic.
    #[cfg(test)]
    fault: AtomicBool,
}

impl AudioRun {
    fn new(
        config: AudioConfig,
        epoch: Instant,
        settings: Arc<arc_swap::ArcSwap<Settings>>,
    ) -> Self {
        Self {
            config,
            epoch,
            settings,
            running: AtomicBool::new(true),
            sample_rate: AtomicU32::new(0),
            captured: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            processed: AtomicU64::new(0),
            period_drops: AtomicU64::new(0),
            candidates: AtomicU64::new(0),
            event_overruns: AtomicU64::new(0),
            snippet_drops: AtomicU64::new(0),
            envelope_drops: AtomicU64::new(0),
            peak: AtomicU32::new(0),
            last_trigger: AtomicU32::new(0),
            peak_hold: AtomicU32::new(0),
            max_peak: AtomicU32::new(0),
            peak_resets: AtomicU64::new(0),
            noise_floor: AtomicU64::new(f64::NAN.to_bits()),
            trigger_level: AtomicU64::new(f64::NAN.to_bits()),
            clock: arc_swap::ArcSwap::from_pointee(ClockStats::default()),
            detector: arc_swap::ArcSwap::from_pointee(DetectorStats::default()),
            error: RwLock::new(None),
            input: RwLock::new(None),
            input_reason: RwLock::new(None),
            camera: None,
            opened: AtomicBool::new(false),
            last_data_us: AtomicI64::new(i64::MIN),
            input_channels: AtomicU32::new(1),
            selected_channel: AtomicU32::new(0),
            #[cfg(test)]
            fault: AtomicBool::new(false),
        }
    }
}

fn finite_or_null(bits: &AtomicU64) -> Value {
    let value = f64::from_bits(bits.load(Ordering::Relaxed));
    if value.is_finite() {
        json!(value)
    } else {
        Value::Null
    }
}

/// Per-sample DSP state of the capture worker (not the audio callback):
/// the core onset detector, the clock model, live settings and the
/// peak-hold meter. It only touches atomics shared with the HTTP side (A4).
struct SampleProcessor {
    detector: OnsetDetector,
    clock: AudioClock,
    rate: u64,
    hold: PeakHold,
    applied_settings: Arc<Settings>,
    applied_resets: u64,
    published_hold: f32,
    last_publish_index: u64,
}

/// Samples between peak-hold publications when the level is falling
/// (5 ms at 48 kHz); a rising level is published immediately.
const HOLD_PUBLISH_SAMPLES: u64 = 240;

impl SampleProcessor {
    fn new(run: &AudioRun, rate: u32) -> Result<Self, String> {
        let settings = run.settings.load_full();
        Ok(Self {
            detector: OnsetDetector::new(OnsetConfig::from_settings(&settings.audio), rate)?,
            clock: AudioClock::new(rate)?,
            rate: u64::from(rate.max(1)),
            hold: PeakHold::new(PEAK_HOLD_WINDOW_US)?,
            applied_settings: settings,
            applied_resets: 0,
            published_hold: 0.0,
            last_publish_index: 0,
        })
    }

    /// Applies changed live settings (validated by the settings store).
    fn refresh(&mut self, run: &AudioRun) {
        let settings = run.settings.load();
        if !Arc::ptr_eq(&settings, &self.applied_settings) {
            if let Err(error) = self
                .detector
                .set_config(OnsetConfig::from_settings(&settings.audio))
            {
                *run.error
                    .write()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(error);
            }
            self.applied_settings = Arc::clone(&settings);
        }
        let resets = run.peak_resets.load(Ordering::Acquire);
        if resets != self.applied_resets {
            self.applied_resets = resets;
            self.hold.clear();
            self.published_hold = 0.0;
            run.peak_hold.store(0, Ordering::Relaxed);
        }
    }

    /// Processes one sample; returns a completed candidate.
    fn process(&mut self, run: &AudioRun, value: f32, index: u64) -> Option<Candidate> {
        let t_us = i64::try_from(index.saturating_mul(1_000_000) / self.rate).unwrap_or(i64::MAX);
        if value.is_finite() {
            let level = value.abs();
            self.hold.observe(t_us, level);
            run.max_peak.fetch_max(level.to_bits(), Ordering::Relaxed);
            if level > self.published_hold
                || index.saturating_sub(self.last_publish_index) >= HOLD_PUBLISH_SAMPLES
            {
                self.published_hold = self.hold.hold(t_us);
                self.last_publish_index = index;
                run.peak_hold
                    .store(self.published_hold.to_bits(), Ordering::Relaxed);
            }
        }
        let mut found = None;
        self.detector
            .process(value, index, &mut |candidate| found = Some(candidate));
        found
    }

    /// Publishes the meters and diagnostics (once per drained block).
    fn publish(&self, run: &AudioRun) {
        let nf = self.detector.noise_floor_db().unwrap_or(f64::NAN);
        run.noise_floor.store(nf.to_bits(), Ordering::Relaxed);
        run.trigger_level
            .store(self.detector.threshold_db().to_bits(), Ordering::Relaxed);
        run.clock.store(Arc::new(self.clock.stats()));
        run.detector.store(Arc::new(self.detector.stats()));
    }

    /// Onset time in µs since the epoch from the clock model; the nominal
    /// rate before the first period stamp.
    fn onset_us(&self, index: u64) -> i64 {
        self.clock.t_us(index).unwrap_or_else(|| {
            i64::try_from(index.saturating_mul(1_000_000) / self.rate).unwrap_or(i64::MAX)
        })
    }
}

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
                let key = presence::sound_cards()
                    .map(|cards| format!("{selected}\n{:?}\n{cards}", camera.as_deref()));
                let due = self
                    .presence_pace
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .due(key, Instant::now());
                if !due {
                    return;
                }
                input::choice(&selected, camera.as_deref()).map(|choice| {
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
    fn follow_selection(&self, selected: &str) {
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
    fn reopen_for_camera_microphone(&self, selected: &str, choice: &MicChoice) {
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

    /// The microphone that the status shows: the input of the wanted
    /// capture, or after a stop the stored selection, which a client can
    /// change before the next start (FR-CAP-009). The simulated microphone
    /// is never stored, so it stays the choice of the client.
    fn reported_device<'a>(&self, of_run: &'a str, settings: &'a Settings) -> &'a str {
        let wanted = self
            .wanted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some();
        if wanted || of_run == crate::sim::MICROPHONE_ID {
            return of_run;
        }
        settings.audio.device_id.as_deref().unwrap_or("auto")
    }

    pub fn status(&self) -> Value {
        self.collect_snippets();
        let settings = self.settings();
        let fingerprints: BTreeMap<&str, Value> = FireKind::ALL
            .iter()
            .map(|kind| {
                let print = self
                    .fingerprints
                    .read()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get(kind)
                    .map_or(Value::Null, |print| json!(print));
                (kind.as_str(), print)
            })
            .collect();
        let teach = self.teach_status();
        let snippets = json!({
            "policy": settings.audio.save_snippets,
            "stored": self.snippets.read().unwrap_or_else(std::sync::PoisonError::into_inner).len(),
            "evicted": self.snippets_evicted.load(Ordering::Relaxed),
            "outbox_dropped": self.snippet_outbox_dropped.load(Ordering::Relaxed),
            "capacity": SNIPPET_RING,
        });
        let common = json!({
            "settings": {
                "hp_hz": settings.audio.hp_hz,
                "abs_threshold_db": settings.audio.abs_threshold_db,
                "snr_margin_db": settings.audio.snr_margin_db,
                "preset": settings.audio.preset,
            },
            "fingerprints": fingerprints,
            "live_fire_mode": self.live_fire_mode(),
            "teach": teach,
            "snippets": snippets,
            "stopped_by_user": self.stopped_by_user.load(Ordering::Relaxed),
            "last_event": *self.last_event.read().unwrap_or_else(std::sync::PoisonError::into_inner),
            "recent_events": *self.recent_events.read().unwrap_or_else(std::sync::PoisonError::into_inner),
        });
        let current = self
            .current
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let link = serde_json::to_value(self.link.snapshot()).unwrap_or(Value::Null);
        let Some(run) = current.as_ref() else {
            let mut status = json!({
                "running": false,
                "config": AudioConfig::from_settings(
                    settings.audio.device_id.as_deref().unwrap_or("auto"),
                    &settings,
                ),
                "link": link,
            });
            merge(&mut status, common);
            return status;
        };
        let clock = **run.clock.load();
        let detector = **run.detector.load();
        let mut status = json!({
            // A retry after a loss installs a new run before its open
            // fails; it is not running until the input opened (FR-CAP-008).
            "running":run.running.load(Ordering::Acquire) && run.opened.load(Ordering::Acquire),
            "config":AudioConfig::from_settings(
                self.reported_device(&run.config.device_id, &settings),
                &settings,
            ),
            "sample_rate":run.sample_rate.load(Ordering::Relaxed), "channels":1,
            // The stereo-to-mono step (docs/09 §2): the input channels,
            // the mode and the channel that `max` uses.
            "input_channels":run.input_channels.load(Ordering::Relaxed),
            "channel_mode":settings.audio.channel_mode,
            "selected_channel":run.selected_channel.load(Ordering::Relaxed),
            // Requested device buffer (NFR-LAT-003).
            "requested_buffer_us": requested_buffer_us(),
            "captured_samples":run.captured.load(Ordering::Relaxed),
            "dropped_samples":run.dropped.load(Ordering::Relaxed),
            "candidates":run.candidates.load(Ordering::Relaxed),
            "event_overruns":run.event_overruns.load(Ordering::Relaxed),
            "envelope_drops":run.envelope_drops.load(Ordering::Relaxed),
            "level_dbfs":peak_dbfs(f32::from_bits(run.peak.load(Ordering::Relaxed))),
            "last_trigger_dbfs":peak_dbfs(f32::from_bits(run.last_trigger.load(Ordering::Relaxed))),
            "peak_hold_dbfs":peak_dbfs(f32::from_bits(run.peak_hold.load(Ordering::Relaxed))),
            "peak_hold_window_ms":PEAK_HOLD_WINDOW_US / 1000,
            "max_dbfs":peak_dbfs(f32::from_bits(run.max_peak.load(Ordering::Relaxed))),
            "peak_resets":run.peak_resets.load(Ordering::Relaxed),
            "noise_floor_dbfs":finite_or_null(&run.noise_floor),
            "trigger_dbfs":finite_or_null(&run.trigger_level),
            "timestamp_kind":"clock_model",
            "clock":{
                "residual_rms_us":clock.residual_rms_us, "drift_ppm":clock.drift_ppm,
                "pairs":clock.pairs, "outliers":clock.outliers, "resyncs":clock.resyncs,
                "period_drops":run.period_drops.load(Ordering::Relaxed),
            },
            "detector":detector,
            "snippet_drops":run.snippet_drops.load(Ordering::Relaxed),
            "error":*run.error.read().unwrap_or_else(std::sync::PoisonError::into_inner),
            "input":*run.input.read().unwrap_or_else(std::sync::PoisonError::into_inner),
            "link": link,
        });
        // While the link is lost, a retry run can exist that has no error of
        // its own yet. Report the loss of the link so that `running`,
        // `error` and `link` always agree (FR-CAP-008).
        if status["link"]["status"] == "lost" {
            status["running"] = Value::Bool(false);
            if status["error"].is_null() {
                status["error"] = status["link"]["last_error"].clone();
            }
        }
        merge(&mut status, common);
        status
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

    /// The live or dry label of a candidate with the fingerprints of the
    /// current equipment profile (FR-SHOT-015, core `classify_candidate`).
    pub fn label(&self, settings: &Settings, features: &Features) -> Label {
        let prints = self
            .fingerprints
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let taught = TaughtFingerprints {
            dry: prints.get(&FireKind::Dry),
            live: prints.get(&FireKind::Live),
        };
        classify_candidate(settings, features, taught)
    }

    pub fn fingerprint(&self, kind: FireKind) -> Option<Fingerprint> {
        self.fingerprints
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&kind)
            .cloned()
    }

    /// `teach` of `GET /api/v1/audio`: the fire kind, the samples and the
    /// samples that "Save" needs, or `null` without a teach run.
    fn teach_status(&self) -> Value {
        self.teach
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .map_or(Value::Null, |run| {
                json!({
                    "fire_kind": run.fire_kind,
                    "samples": run.samples.len(),
                    "needed": TEACH_MIN_SAMPLES,
                })
            })
    }

    /// Starts a teach run of `kind` (FR-SHOT-005). Refused while another
    /// run is active or when the capture does not run.
    pub fn start_teach(&self, kind: FireKind) -> Result<Value, String> {
        if !self.is_running() {
            return Err("Audio capture is not running".to_owned());
        }
        {
            let mut teach = self
                .teach
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(run) = teach.as_ref() {
                return Err(format!(
                    "A teach run of the fire kind {} is active",
                    run.fire_kind.as_str()
                ));
            }
            *teach = Some(TeachRun {
                fire_kind: kind,
                samples: VecDeque::new(),
                last_onset_us: None,
            });
        }
        tracing::info!(fire_kind = kind.as_str(), "teach run started");
        Ok(self.teach_status())
    }

    /// Offers a candidate that passed G2 and G3 to the teach run. Returns
    /// true when the run keeps it as a sample.
    pub fn offer_teach_sample(
        &self,
        onset_us: i64,
        features: Features,
        refractory_us: i64,
    ) -> bool {
        let mut teach = self
            .teach
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(run) = teach.as_mut() else {
            return false;
        };
        if run
            .last_onset_us
            .is_some_and(|last| onset_us - last < refractory_us)
        {
            return false;
        }
        run.last_onset_us = Some(onset_us);
        run.samples.push_back(features);
        while run.samples.len() > TEACH_SAMPLES {
            run.samples.pop_front();
        }
        true
    }

    /// "Save" of the teach run (FR-SHOT-005): trains the fingerprint of its
    /// fire kind from the last 5 to 10 samples and ends the run. With too
    /// few samples the run stays active and nothing is stored.
    pub fn finish_teach(&self) -> Result<(FireKind, Fingerprint), String> {
        let mut teach = self
            .teach
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let run = teach
            .as_ref()
            .ok_or_else(|| "No teach run is active".to_owned())?;
        if run.samples.len() < TEACH_MIN_SAMPLES {
            return Err(format!(
                "{} of {TEACH_MIN_SAMPLES} shots",
                run.samples.len()
            ));
        }
        let samples: Vec<Features> = run.samples.iter().copied().collect();
        let print = Fingerprint::train(&samples, false)?;
        let kind = run.fire_kind;
        *teach = None;
        drop(teach);
        self.fingerprints
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(kind, print.clone());
        tracing::info!(
            fire_kind = kind.as_str(),
            samples = print.shots,
            "fingerprint taught"
        );
        Ok((kind, print))
    }

    /// Cancels the teach run. Returns false without a run.
    pub fn cancel_teach(&self) -> bool {
        let run = self
            .teach
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(run) = &run {
            tracing::info!(
                fire_kind = run.fire_kind.as_str(),
                samples = run.samples.len(),
                "teach run cancelled"
            );
        }
        run.is_some()
    }

    pub fn delete_fingerprint(&self, kind: FireKind) -> bool {
        self.fingerprints
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&kind)
            .is_some()
    }

    fn mark_decided(&self, id: u64, accepted: bool) {
        self.collect_snippets();
        let policy = self.settings().audio.save_snippets;
        {
            let mut snippets = self
                .snippets
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !accepted && policy == SaveSnippets::Accepted {
                snippets.retain(|snippet| snippet.id != id);
            } else if let Some(snippet) = snippets.iter_mut().find(|snippet| snippet.id == id) {
                snippet.accepted = Some(accepted);
            }
        }
        let mut decided = self
            .decided
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        decided.push_back((id, accepted));
        while decided.len() > DECIDED_MEMORY {
            decided.pop_front();
        }
    }

    /// Moves finished snippets from the worker into the bounded ring.
    pub fn collect_snippets(&self) {
        let policy = self.settings().audio.save_snippets;
        while let Some(data) = self.snippets_in.pop() {
            let accepted = self
                .decided
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .rev()
                .find(|(id, _)| *id == data.id)
                .map(|(_, accepted)| *accepted);
            let keep = match policy {
                SaveSnippets::Off => false,
                SaveSnippets::Accepted => accepted != Some(false),
                SaveSnippets::AcceptedAndRejected => true,
            };
            if !keep {
                continue;
            }
            let mut snippets = self
                .snippets
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if snippets.len() == SNIPPET_RING {
                snippets.pop_front();
                self.snippets_evicted.fetch_add(1, Ordering::Relaxed);
            }
            let pcm = Arc::new(data.pcm);
            snippets.push_back(StoredSnippet {
                id: data.id,
                rate: data.rate,
                pcm: Arc::clone(&pcm),
                accepted,
            });
            let mut outbox = self
                .snippet_outbox
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if outbox.len() == SNIPPET_OUTBOX {
                outbox.pop_front();
                self.snippet_outbox_dropped.fetch_add(1, Ordering::Relaxed);
            }
            outbox.push_back((data.id, data.rate, pcm));
        }
    }

    /// Snippets kept since the last call, for the session store
    /// (id, sample rate, PCM16).
    pub fn take_snippets(&self) -> Vec<SnippetPcm> {
        self.collect_snippets();
        self.snippet_outbox
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .drain(..)
            .collect()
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

    /// The shot fingerprints by fire kind, and the kept keys (`retired`).
    /// They belong to the current equipment profile (docs/16
    /// `fingerprints_json`, FR-SHOT-005).
    pub fn fingerprints_json(&self) -> Value {
        let mut all = self
            .fingerprints_kept
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        for (kind, print) in self
            .fingerprints
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
        {
            all.insert(kind.as_str().to_owned(), json!(print));
        }
        Value::Object(all)
    }

    /// Installs the stored fingerprints of the current equipment profile in
    /// place of all others. A key that is not a fire kind (`retired`) is
    /// kept for the next save and not used. Invalid stored data gives no
    /// fingerprint for that key and an error: the label and G6 never use
    /// the fingerprints of another profile.
    pub fn load_fingerprints(&self, value: &Value) -> Result<(), String> {
        let mut prints = BTreeMap::new();
        let mut kept = serde_json::Map::new();
        let mut errors = Vec::new();
        match value {
            Value::Null => {}
            Value::Object(map) => {
                for (key, print) in map {
                    let Some(kind) = FireKind::ALL.into_iter().find(|kind| kind.as_str() == key)
                    else {
                        kept.insert(key.clone(), print.clone());
                        continue;
                    };
                    match serde_json::from_value::<Fingerprint>(print.clone()) {
                        Ok(print) => {
                            prints.insert(kind, print);
                        }
                        Err(error) => errors.push(format!("{key}: {error}")),
                    }
                }
            }
            other => errors.push(format!("not an object: {other}")),
        }
        *self
            .fingerprints
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = prints;
        *self
            .fingerprints_kept
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = kept;
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    #[cfg(test)]
    pub fn has_snippet(&self, id: u64) -> bool {
        self.collect_snippets();
        self.snippets
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .any(|snippet| snippet.id == id)
    }

    /// The candidate's snippet as a 16-bit mono WAV file.
    pub fn snippet_wav(&self, id: u64) -> Option<Vec<u8>> {
        self.collect_snippets();
        let snippets = self
            .snippets
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let snippet = snippets.iter().find(|snippet| snippet.id == id)?;
        Some(wav_pcm16(snippet.rate, &snippet.pcm))
    }

    #[cfg(test)]
    fn push_snippet(&self, id: u64, pcm: Vec<i16>) {
        assert!(self
            .snippets_in
            .push(SnippetData {
                id,
                rate: 48_000,
                pcm
            })
            .is_ok());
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

    fn stop_worker(&self, worker: &mut Option<JoinHandle<()>>) {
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
    fn start_run(&self, config: AudioConfig, opener: Opener) -> Result<(), String> {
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
    fn open(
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
        let run = Arc::new(AudioRun {
            camera: camera.clone(),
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

fn merge(into: &mut Value, from: Value) {
    if let (Some(into), Value::Object(from)) = (into.as_object_mut(), from) {
        into.extend(from);
    }
}

/// 16-bit PCM mono WAV (RIFF) bytes.
pub fn wav_pcm16(rate: u32, pcm: &[i16]) -> Vec<u8> {
    let data_len = (pcm.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + pcm.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for sample in pcm {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

/// Stops a run because its device stopped, and keeps the reason. A stop
/// that the station requested (running is already false) keeps no error.
fn device_stopped(run: &AudioRun, reason: &str) {
    if run.running.swap(false, Ordering::AcqRel) {
        *run.error
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(reason.to_owned());
    }
}

/// Gives a panic of `run` as [`WORKER_FAULT`]. A worker that ended with a
/// panic would leave a run that looks active and finds no sound; as a lost
/// microphone, the supervisor opens the input again (FR-CAP-008).
fn without_panic(run: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
        .unwrap_or_else(|_| Err(WORKER_FAULT.to_owned()))
}

/// Who opens the input.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Opener {
    /// A start of the user. It clears the shown sound events.
    User,
    /// The supervisor, for the capture in `wanted` that does not run.
    Retry,
    /// The supervisor, for the camera microphone in place of the input that
    /// runs.
    Replace,
}

struct WorkerQueues {
    candidates: Arc<ArrayQueue<SoundCandidate>>,
    snippets: Arc<ArrayQueue<SnippetData>>,
    envelope: Arc<ArrayQueue<EnvelopeRecord>>,
    /// The `record-raw` tap (FR-DATA-009), or none.
    recorder: Arc<arc_swap::ArcSwapOption<crate::recording::RecorderTap>>,
}

/// The DSP worker: drains the callback queues and runs the detector.
struct Worker {
    processor: SampleProcessor,
    envelope: oosst_core::audio::dsp::EnvelopeDecimator,
    pending_snippets: Vec<(u64, u64)>,
    ids: Arc<AtomicU64>,
}

impl Worker {
    fn handle(
        &mut self,
        run: &Arc<AudioRun>,
        queues: &WorkerQueues,
        sample: &AudioSample,
    ) -> Result<(), String> {
        // `record-raw` (FR-DATA-009): the bounded tap never waits (A4),
        // except in a lossless recording of the simulated devices.
        if let Some(tap) = queues.recorder.load().as_ref() {
            let processor = &self.processor;
            tap.push_sample(
                sample.value,
                sample.index,
                u32::try_from(processor.rate).unwrap_or(48_000),
                |index| processor.onset_us(index),
            );
        }
        let found = self.processor.process(run, sample.value, sample.index);
        // `audio.env.v1` (FR-DATA-003): a full queue drops the oldest
        // record and counts it (A4, A10).
        let envelope = self.processor.detector.envelope();
        if let Some((first, record)) = self.envelope.push(sample.index, envelope) {
            let at_us = self.processor.onset_us(first);
            if queues
                .envelope
                .force_push(EnvelopeRecord { at_us, record })
                .is_some()
            {
                run.envelope_drops.fetch_add(1, Ordering::Relaxed);
            }
        }
        let Some(candidate) = found else {
            return Ok(());
        };
        run.candidates.fetch_add(1, Ordering::Relaxed);
        run.last_trigger.store(
            (oosst_core::audio::dsp::db_to_amplitude(candidate.features.peak_db) as f32).to_bits(),
            Ordering::Relaxed,
        );
        let id = self.ids.fetch_add(1, Ordering::Relaxed);
        let onset_us = self.processor.onset_us(candidate.onset_index);
        if run.settings.load().audio.save_snippets != SaveSnippets::Off {
            if self.pending_snippets.len() < SNIPPET_PENDING {
                self.pending_snippets.push((id, candidate.onset_index));
            } else {
                run.snippet_drops.fetch_add(1, Ordering::Relaxed);
            }
        }
        if queues
            .candidates
            .push(SoundCandidate {
                id,
                onset_us,
                candidate,
                run: Arc::clone(run),
            })
            .is_err()
        {
            run.event_overruns.fetch_add(1, Ordering::Relaxed);
            run.running.store(false, Ordering::Release);
            return Err("Audio candidate queue overflow; capture stopped".to_owned());
        }
        Ok(())
    }

    /// Extracts finished snippets (pure core function) and hands them over.
    fn snippets(&mut self, run: &AudioRun, queues: &WorkerQueues) {
        let rate = run.sample_rate.load(Ordering::Relaxed);
        let detector = &self.processor.detector;
        self.pending_snippets
            .retain(|&(id, onset)| match detector.snippet(onset) {
                SnippetStatus::Pending => true,
                SnippetStatus::Lost => {
                    run.snippet_drops.fetch_add(1, Ordering::Relaxed);
                    false
                }
                SnippetStatus::Ready(pcm) => {
                    if queues
                        .snippets
                        .force_push(SnippetData { id, rate, pcm })
                        .is_some()
                    {
                        run.snippet_drops.fetch_add(1, Ordering::Relaxed);
                    }
                    false
                }
            });
    }
}

/// The audio-callback part of capture: copies one period into the worker
/// queues with the host instant of its first sample. It never blocks or
/// allocates (A4); full queues drop the oldest entry and count it (A10).
#[derive(Clone)]
struct PeriodSink {
    run: Arc<AudioRun>,
    samples: Arc<ArrayQueue<AudioSample>>,
    periods: Arc<ArrayQueue<(u64, i64)>>,
}

impl PeriodSink {
    /// The free space of the sample ring, in samples.
    fn free_samples(&self) -> usize {
        self.samples.capacity() - self.samples.len()
    }

    /// The dataset microphone of `replay` and the simulated microphone in
    /// record mode (FR-DATA-009) wait until the rings have space for a
    /// period of `samples`, in steps of 1 ms, while the capture runs. The audio callback of a real microphone never
    /// calls it (A4).
    fn wait_for_space(&self, samples: usize) {
        while (self.free_samples() < samples || self.periods.is_full())
            && self.run.running.load(Ordering::Acquire)
        {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn push(&self, values: &[f32], first_at: Instant) {
        let run = &self.run;
        let first = run
            .captured
            .fetch_add(values.len() as u64, Ordering::Relaxed);
        let host_us = if first_at >= run.epoch {
            first_at.duration_since(run.epoch).as_micros() as i64
        } else {
            -(run.epoch.duration_since(first_at).as_micros() as i64)
        };
        if self.periods.force_push((first, host_us)).is_some() {
            run.period_drops.fetch_add(1, Ordering::Relaxed);
        }
        let mut peak = 0.0_f32;
        for (index, value) in values.iter().copied().enumerate() {
            if value.is_finite() {
                peak = peak.max(value.abs());
            }
            let sample = AudioSample {
                value,
                index: first + index as u64,
            };
            if self.samples.force_push(sample).is_some() {
                run.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
        run.peak.store(peak.to_bits(), Ordering::Relaxed);
    }
}

/// Requested capture format (NFR-LAT-003): 3 periods of 256 frames at
/// 48 kHz, so the device buffer holds 16 ms, below the 20 ms limit.
pub const CAPTURE_RATE: u32 = 48_000;
pub const PERIOD_FRAMES: u32 = 256;
pub const PERIODS: u32 = 3;
/// Mono frames per stereo-to-mono step in the audio callback. The buffer is
/// allocated before the device starts.
const MONO_CHUNK: usize = 1024;

/// The requested device buffer, µs.
pub fn requested_buffer_us() -> u64 {
    u64::from(PERIOD_FRAMES * PERIODS) * 1_000_000 / u64::from(CAPTURE_RATE)
}

/// Opens the native input (not started) through miniaudio. The input is
/// chosen by the preference and fallback rules (FR-CAP-009).
fn open_native(
    run: &Arc<AudioRun>,
    sink: PeriodSink,
    camera: Option<&oosst_core::devices::identity::DeviceIdentity>,
) -> Result<Device, String> {
    #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
    let mut context = Context::new(&[], None).map_err(|error| error.to_string())?;
    // A removed USB microphone must end the capture (FR-CAP-008).
    #[cfg(target_os = "linux")]
    alsa_read::end_after_loss(&mut context);
    let mut config = DeviceConfig::new(DeviceType::Capture);
    let resolved = input::resolve(&context, &run.config.device_id, camera)?;
    tracing::info!(
        selection = run.config.device_id,
        input = resolved.name,
        reason = ?resolved.reason,
        "Audio input selected"
    );
    *run.input
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(resolved.to_json());
    *run.input_reason
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(resolved.reason);
    if let Some(device) = resolved.device {
        config.capture_mut().set_device_id(Some(device));
    }
    config.capture_mut().set_format(Format::F32);
    // Two channels: a stereo input gives both, and miniaudio copies a mono
    // input to both. The callback makes one channel with
    // `audio.channel_mode` (docs/09 §2).
    config.capture_mut().set_channels(2);
    config.set_sample_rate(CAPTURE_RATE);
    config.set_period_size_in_frames(PERIOD_FRAMES);
    config.set_periods(PERIODS);
    // Host time of each period's first sample (docs/09 §2), for the clock
    // model. miniaudio gives no driver timestamp, so it is the callback
    // arrival time minus the period duration.
    let mut selector = ChannelSelector::new(CAPTURE_RATE);
    let mut mono = vec![0.0_f32; MONO_CHUNK];
    let channel_run = Arc::clone(run);
    config.set_data_callback(move |device, _output, input| {
        let values = input.as_samples::<f32>();
        let channels = (device.capture().channels() as usize).max(1);
        let rate = u64::from(device.sample_rate().max(1));
        let arrived = Instant::now();
        let frames = values.len() / channels;
        let mut first_at = arrived
            .checked_sub(Duration::from_nanos(frames as u64 * 1_000_000_000 / rate))
            .unwrap_or(arrived);
        // `ArcSwap::load` takes no lock (A4).
        let mode = channel_run.settings.load().audio.channel_mode;
        for chunk in values.chunks(MONO_CHUNK * channels) {
            let written = selector.mono_into(chunk, channels, mode, &mut mono);
            sink.push(&mono[..written], first_at);
            first_at += Duration::from_nanos(written as u64 * 1_000_000_000 / rate);
        }
        channel_run
            .selected_channel
            .store(selector.selected() as u32, Ordering::Relaxed);
        channel_run
            .input_channels
            .store(channels as u32, Ordering::Relaxed);
    });
    let stop_run = Arc::clone(run);
    config.set_stop_callback(move |_device| {
        // A stop that the station did not request: the device is gone.
        device_stopped(&stop_run, "Microphone lost: the audio input stopped");
    });
    Device::new(Some(context), &config)
        .map_err(|error| input::open_error(error, std::env::consts::OS))
}

fn capture(
    run: &Arc<AudioRun>,
    queues: &WorkerQueues,
    ids: &Arc<AtomicU64>,
    ready: &std::sync::mpsc::SyncSender<Result<(), String>>,
    simulator: Option<Arc<crate::sim::SimDevices>>,
    camera: Option<&oosst_core::devices::identity::DeviceIdentity>,
    link: &crate::device_link::DeviceLink,
) -> Result<(), String> {
    let samples = Arc::new(ArrayQueue::<AudioSample>::new(48_000 * 5));
    let periods = Arc::new(ArrayQueue::<(u64, i64)>::new(4096));
    let sink = PeriodSink {
        run: Arc::clone(run),
        samples: Arc::clone(&samples),
        periods: Arc::clone(&periods),
    };
    // The simulated microphone in record mode waits for the camera clock,
    // so a slow vision thread can stop its audio for more than the watchdog
    // time (FR-DATA-009, design D7 of `lossless-record-simulator`). The
    // dataset microphone of `replay` can be late on a busy computer, and a
    // restart of the input would lose its audio. Both report their own
    // disconnect faults, so the watchdog does not apply.
    let watchdog = !simulator
        .as_ref()
        .is_some_and(|simulator| simulator.lossless());
    // Simulator mode has only the simulated microphone (FR-CAP-011).
    let simulated = match simulator {
        Some(simulator) if run.config.device_id == crate::sim::MICROPHONE_ID => Some(simulator),
        Some(_) => {
            return Err(format!(
                "Audio input {} is not available: the station runs with simulated devices",
                run.config.device_id
            ))
        }
        None => None,
    };
    let native = match &simulated {
        Some(_) => None,
        None => Some(open_native(run, sink.clone(), camera)?),
    };
    let rate = match (&native, &simulated) {
        (Some(device), _) => device.sample_rate(),
        (None, Some(simulator)) => simulator.scenario.audio.rate,
        (None, None) => return Err("No audio input".to_owned()),
    };
    run.sample_rate.store(rate, Ordering::Relaxed);
    let mut worker = Worker {
        processor: SampleProcessor::new(run, rate)?,
        envelope: oosst_core::audio::dsp::EnvelopeDecimator::new(rate),
        pending_snippets: Vec::with_capacity(SNIPPET_PENDING),
        ids: Arc::clone(ids),
    };
    // The open input lives until capture ends; dropping it stops it.
    if let Some(device) = &native {
        device
            .start()
            .map_err(|error| input::open_error(error, std::env::consts::OS))?;
    }
    let simulated_input = match simulated {
        Some(simulator) => {
            *run.input
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(json!({
                "id": crate::sim::MICROPHONE_ID,
                "name": crate::sim::MICROPHONE_NAME,
                "reason": "selected",
            }));
            let lost_run = Arc::clone(run);
            // The dataset microphone of `replay` and the microphone in the
            // record mode of `record-raw --simulate` drop no sample
            // (FR-DATA-009); the scenario microphone of a live session
            // behaves like a real one.
            let lossless = simulator.lossless();
            Some(crate::sim::microphone::start(
                simulator,
                move |values, first_at| {
                    if lossless {
                        sink.wait_for_space(values.len());
                    }
                    sink.push(values, first_at);
                },
                move |reason| device_stopped(&lost_run, reason),
            )?)
        }
        None => None,
    };
    run.opened.store(true, Ordering::Release);
    let _ = ready.send(Ok(()));
    let result =
        without_panic(|| watch(run, queues, link, &samples, &periods, &mut worker, watchdog));
    end_capture(run, link, result, move || {
        drop(simulated_input);
        drop(native);
    })
}

/// Ends a capture after its input opened (FR-CAP-008). A loss goes to the
/// device link first; then `close` closes the input. The close of a removed
/// WASAPI input can block for about 2 s, so a report after the close is too
/// late for the 1 s limit. A requested stop leaves no error and no report.
fn end_capture(
    run: &AudioRun,
    link: &crate::device_link::DeviceLink,
    result: Result<(), String>,
    close: impl FnOnce(),
) -> Result<(), String> {
    if let Err(error) = &result {
        run.running.store(false, Ordering::Release);
        *run.error
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(error.clone());
    }
    let error = run
        .error
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    if let Some(error) = error {
        let last = run.last_data_us.load(Ordering::Acquire);
        let last_data_at =
            (last != i64::MIN).then(|| run.epoch + Duration::from_micros(last.max(0) as u64));
        link.lost(&run.config.device_id, &error, last_data_at);
    }
    close();
    result
}

/// The capture loop of the DSP worker: the watchdog, the clock model and
/// the detector. Returns when the run stops or the input is lost.
fn watch(
    run: &Arc<AudioRun>,
    queues: &WorkerQueues,
    link: &crate::device_link::DeviceLink,
    samples: &ArrayQueue<AudioSample>,
    periods: &ArrayQueue<(u64, i64)>,
    worker: &mut Worker,
    watchdog: bool,
) -> Result<(), String> {
    let opened_at = Instant::now();
    let mut seen = run.captured.load(Ordering::Relaxed);
    let mut last_data_at: Option<Instant> = None;
    while run.running.load(Ordering::Acquire) {
        #[cfg(test)]
        assert!(!run.fault.load(Ordering::Relaxed), "a fault of the test");
        // Watchdog (NFR-REL-003): audio must keep arriving.
        let captured = run.captured.load(Ordering::Relaxed);
        let now = Instant::now();
        if captured != seen {
            if last_data_at.is_none() {
                link.connected(&run.config.device_id);
            }
            seen = captured;
            last_data_at = Some(now);
            run.last_data_us.store(
                i64::try_from(now.saturating_duration_since(run.epoch).as_micros())
                    .unwrap_or(i64::MAX),
                Ordering::Release,
            );
        } else {
            let (since, limit) = match last_data_at {
                Some(at) => (at, WATCHDOG),
                None => (opened_at, FIRST_AUDIO_TIMEOUT),
            };
            if watchdog && now.saturating_duration_since(since) > limit {
                return Err(format!(
                    "Microphone lost: no audio for {} ms",
                    limit.as_millis()
                ));
            }
        }
        while let Some((first, host_us)) = periods.pop() {
            worker.processor.clock.observe(first, host_us);
        }
        worker.processor.refresh(run);
        let mut drained = 0_u64;
        while let Some(sample) = samples.pop() {
            worker.handle(run, queues, &sample)?;
            drained += 1;
            if drained == 1024 {
                break;
            }
        }
        run.processed.fetch_add(drained, Ordering::Release);
        worker.snippets(run, queues);
        worker.processor.publish(run);
        if drained == 0 {
            std::thread::park_timeout(Duration::from_millis(1));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "audio_tests.rs"]
mod tests;
