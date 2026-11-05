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

use crossbeam_queue::ArrayQueue;
use miniaudio::{Context, Device, DeviceConfig, DeviceType, Format};
use oosst_core::audio::{
    clock::ClockStats, fingerprint::Fingerprint, onset::DetectorStats, peak_dbfs, AudioClock,
    Candidate, Features, FireMode, OnsetConfig, OnsetDetector, PeakHold, SnippetStatus,
    ThresholdSettings, PEAK_HOLD_WINDOW_US,
};
use oosst_core::settings::{SaveSnippets, Settings};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
        Arc, Mutex, RwLock,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// `POST /api/v1/audio/start` body. The three numeric fields are written
/// through to the settings (`audio.abs_threshold_db`, `audio.refractory_ms`,
/// `av_offset_us`), so the schema stays the single source (A3).
#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct AudioConfig {
    pub device_id: String,
    pub threshold_dbfs: f64,
    pub refractory_ms: u32,
    pub av_offset_ms: f64,
    /// Fire mode until sessions carry one (Q-SHOT-5).
    pub fire_mode: FireMode,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self::from_settings("default", FireMode::default(), &Settings::default())
    }
}

impl AudioConfig {
    fn from_settings(device_id: &str, fire_mode: FireMode, settings: &Settings) -> Self {
        Self {
            device_id: device_id.to_owned(),
            threshold_dbfs: settings.audio.abs_threshold_db,
            refractory_ms: settings.audio.refractory_ms,
            av_offset_ms: f64::from(settings.av_offset_us) / 1000.0,
            fire_mode,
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
        Ok(json!({
            "audio": {"abs_threshold_db": self.threshold_dbfs, "refractory_ms": self.refractory_ms},
            "av_offset_us": libm::round(self.av_offset_ms * 1000.0) as i64,
        }))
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
    pub fire_mode: FireMode,
    run: Arc<AudioRun>,
}

impl SoundCandidate {
    pub fn is_active(&self) -> bool {
        self.run.running.load(Ordering::Acquire)
    }
}

struct AudioSample {
    value: f32,
    index: u64,
}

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
/// Snippet requests the worker tracks at once.
const SNIPPET_PENDING: usize = 16;
/// Decided events remembered for snippets that complete later.
const DECIDED_MEMORY: usize = 64;
/// Accepted shot features kept per fire mode for fingerprint training.
const TRAINING_SHOTS: usize = oosst_core::audio::fingerprint::MAX_TRAINING_SHOTS;

struct AudioRun {
    config: AudioConfig,
    /// Station clock zero of `onset_us` (shared by all runs).
    epoch: Instant,
    settings: Arc<arc_swap::ArcSwap<Settings>>,
    running: AtomicBool,
    sample_rate: AtomicU32,
    captured: AtomicU64,
    dropped: AtomicU64,
    period_drops: AtomicU64,
    candidates: AtomicU64,
    event_overruns: AtomicU64,
    snippet_drops: AtomicU64,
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
            period_drops: AtomicU64::new(0),
            candidates: AtomicU64::new(0),
            event_overruns: AtomicU64::new(0),
            snippet_drops: AtomicU64::new(0),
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
    current: RwLock<Option<Arc<AudioRun>>>,
    worker: Mutex<Option<JoinHandle<()>>>,
    candidates: Arc<ArrayQueue<SoundCandidate>>,
    snippets_in: Arc<ArrayQueue<SnippetData>>,
    snippets: RwLock<VecDeque<StoredSnippet>>,
    decided: RwLock<VecDeque<(u64, bool)>>,
    snippets_evicted: AtomicU64,
    fingerprints: RwLock<BTreeMap<FireMode, Fingerprint>>,
    accepted_features: RwLock<BTreeMap<FireMode, VecDeque<Features>>>,
}

impl AudioService {
    pub fn new() -> Self {
        Self {
            epoch: Instant::now(),
            next_id: AtomicU64::new(1),
            settings: Arc::new(arc_swap::ArcSwap::from_pointee(Settings::default())),
            current: RwLock::new(None),
            worker: Mutex::new(None),
            candidates: Arc::new(ArrayQueue::new(256)),
            snippets_in: Arc::new(ArrayQueue::new(SNIPPET_PENDING)),
            snippets: RwLock::new(VecDeque::new()),
            decided: RwLock::new(VecDeque::new()),
            snippets_evicted: AtomicU64::new(0),
            last_event: RwLock::new(Value::Null),
            recent_events: RwLock::new(VecDeque::new()),
            fingerprints: RwLock::new(BTreeMap::new()),
            accepted_features: RwLock::new(BTreeMap::new()),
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

    pub fn status(&self) -> Value {
        self.collect_snippets();
        let settings = self.settings();
        let fingerprints: BTreeMap<&str, Value> = FireMode::ALL
            .iter()
            .map(|mode| {
                let print = self
                    .fingerprints
                    .read()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get(mode)
                    .map_or(Value::Null, |print| json!(print));
                (mode.as_str(), print)
            })
            .collect();
        let training: BTreeMap<&str, usize> = FireMode::ALL
            .iter()
            .map(|mode| {
                let count = self
                    .accepted_features
                    .read()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get(mode)
                    .map_or(0, VecDeque::len);
                (mode.as_str(), count)
            })
            .collect();
        let snippets = json!({
            "policy": settings.audio.save_snippets,
            "stored": self.snippets.read().unwrap_or_else(std::sync::PoisonError::into_inner).len(),
            "evicted": self.snippets_evicted.load(Ordering::Relaxed),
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
            "training_shots": training,
            "snippets": snippets,
            "last_event": *self.last_event.read().unwrap_or_else(std::sync::PoisonError::into_inner),
            "recent_events": *self.recent_events.read().unwrap_or_else(std::sync::PoisonError::into_inner),
        });
        let current = self
            .current
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(run) = current.as_ref() else {
            let mut status = json!({
                "running": false,
                "config": AudioConfig::from_settings("default", FireMode::default(), &settings),
            });
            merge(&mut status, common);
            return status;
        };
        let clock = **run.clock.load();
        let detector = **run.detector.load();
        let mut status = json!({
            "running":run.running.load(Ordering::Acquire),
            "config":AudioConfig::from_settings(&run.config.device_id, run.config.fire_mode, &settings),
            "fire_mode":run.config.fire_mode,
            "sample_rate":run.sample_rate.load(Ordering::Relaxed), "channels":1,
            "captured_samples":run.captured.load(Ordering::Relaxed),
            "dropped_samples":run.dropped.load(Ordering::Relaxed),
            "candidates":run.candidates.load(Ordering::Relaxed),
            "event_overruns":run.event_overruns.load(Ordering::Relaxed),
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
        });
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

    pub fn pop_candidate(&self) -> Option<SoundCandidate> {
        self.candidates.pop()
    }

    /// Queues a synthetic candidate with the given onset (tests).
    #[cfg(test)]
    pub fn inject_candidate(&self, fire_mode: FireMode, peak_db: f64, onset_at: Instant) -> u64 {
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
                fire_mode,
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

    /// Remembers an accepted shot's features for fingerprint training.
    pub fn remember_accepted(&self, mode: FireMode, features: Features) {
        let mut all = self
            .accepted_features
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let shots = all.entry(mode).or_default();
        shots.push_back(features);
        while shots.len() > TRAINING_SHOTS {
            shots.pop_front();
        }
    }

    pub fn fingerprint(&self, mode: FireMode) -> Option<Fingerprint> {
        self.fingerprints
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&mode)
            .cloned()
    }

    /// "Learn my shot" (FR-SHOT-005): trains the fire mode's fingerprint
    /// from its last `n_shots` accepted shots (5–10).
    pub fn train_fingerprint(&self, mode: FireMode, n_shots: usize) -> Result<Fingerprint, String> {
        let shots: Vec<Features> = {
            let all = self
                .accepted_features
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let recent = all
                .get(&mode)
                .map(|shots| shots.iter().copied().collect::<Vec<_>>());
            let recent = recent.unwrap_or_default();
            if recent.len() < n_shots {
                return Err(format!(
                    "Only {} accepted {} shots are available; {n_shots} needed",
                    recent.len(),
                    mode.as_str()
                ));
            }
            recent[recent.len() - n_shots..].to_vec()
        };
        let print = Fingerprint::train(&shots, false)?;
        self.fingerprints
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(mode, print.clone());
        Ok(print)
    }

    pub fn delete_fingerprint(&self, mode: FireMode) -> bool {
        self.fingerprints
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&mode)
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
            snippets.push_back(StoredSnippet {
                id: data.id,
                rate: data.rate,
                pcm: Arc::new(data.pcm),
                accepted,
            });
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

    pub fn stop(&self) {
        let mut worker = self
            .worker
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.stop_worker(&mut worker);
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
    /// numeric fields (see [`AudioConfig::settings_patch`]).
    pub fn start(&self, config: AudioConfig, settings: Arc<Settings>) -> Result<(), String> {
        config.settings_patch()?;
        self.apply_settings(settings);
        let mut worker = self
            .worker
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.stop_worker(&mut worker);
        *self
            .last_event
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Value::Null;
        self.recent_events
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        let run = Arc::new(AudioRun::new(
            config,
            self.epoch,
            Arc::clone(&self.settings),
        ));
        *self
            .current
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::clone(&run));
        let queues = WorkerQueues {
            candidates: Arc::clone(&self.candidates),
            snippets: Arc::clone(&self.snippets_in),
        };
        let ids = Arc::new(AtomicU64::new(
            self.next_id.fetch_add(1 << 32, Ordering::Relaxed),
        ));
        let (ready, result) = std::sync::mpsc::sync_channel(1);
        *worker = Some(std::thread::spawn(move || {
            if let Err(error) = capture(&run, &queues, &ids, &ready) {
                run.running.store(false, Ordering::Release);
                *run.error
                    .write()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(error.clone());
                let _ = ready.try_send(Err(error));
            }
        }));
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

pub fn devices() -> Result<Value, String> {
    let context = Context::new(&[], None).map_err(|error| error.to_string())?;
    let mut devices = vec![json!({"id":"default","name":"System default input"})];
    context
        .with_capture_devices(|inputs| {
            for (index, input) in inputs.iter().enumerate() {
                devices.push(json!({"id":format!("input-{index}"),"name":input.name()}));
            }
        })
        .map_err(|error| error.to_string())?;
    Ok(json!(devices))
}

struct WorkerQueues {
    candidates: Arc<ArrayQueue<SoundCandidate>>,
    snippets: Arc<ArrayQueue<SnippetData>>,
}

/// The DSP worker: drains the callback queues and runs the detector.
struct Worker {
    processor: SampleProcessor,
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
        let Some(candidate) = self.processor.process(run, sample.value, sample.index) else {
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
                fire_mode: run.config.fire_mode,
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

fn capture(
    run: &Arc<AudioRun>,
    queues: &WorkerQueues,
    ids: &Arc<AtomicU64>,
    ready: &std::sync::mpsc::SyncSender<Result<(), String>>,
) -> Result<(), String> {
    let context = Context::new(&[], None).map_err(|error| error.to_string())?;
    let mut config = DeviceConfig::new(DeviceType::Capture);
    if run.config.device_id != "default" {
        let mut selected = None;
        context
            .with_capture_devices(|inputs| {
                for (index, input) in inputs.iter().enumerate() {
                    if format!("input-{index}") == run.config.device_id {
                        selected = Some(input.id().clone());
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        config.capture_mut().set_device_id(Some(
            selected.ok_or("Selected audio input is no longer available")?,
        ));
    }
    config.capture_mut().set_format(Format::F32);
    config.capture_mut().set_channels(1);
    config.set_sample_rate(48_000);
    config.set_period_size_in_frames(256);
    let samples = Arc::new(ArrayQueue::<AudioSample>::new(48_000 * 5));
    // Host time of each period's first sample (docs/09 §2), for the clock
    // model. miniaudio gives no driver timestamp, so it is the callback
    // arrival time minus the period duration.
    let periods = Arc::new(ArrayQueue::<(u64, i64)>::new(4096));
    let callback_samples = Arc::clone(&samples);
    let callback_periods = Arc::clone(&periods);
    let callback_run = Arc::clone(run);
    config.set_data_callback(move |device, _output, input| {
        let values = input.as_samples::<f32>();
        let rate = u64::from(device.sample_rate().max(1));
        let first = callback_run
            .captured
            .fetch_add(values.len() as u64, Ordering::Relaxed);
        let arrived = Instant::now();
        let first_at = arrived
            .checked_sub(Duration::from_nanos(
                values.len() as u64 * 1_000_000_000 / rate,
            ))
            .unwrap_or(arrived);
        let host_us = if first_at >= callback_run.epoch {
            first_at.duration_since(callback_run.epoch).as_micros() as i64
        } else {
            -(callback_run.epoch.duration_since(first_at).as_micros() as i64)
        };
        if callback_periods.force_push((first, host_us)).is_some() {
            callback_run.period_drops.fetch_add(1, Ordering::Relaxed);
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
            if callback_samples.force_push(sample).is_some() {
                callback_run.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
        callback_run.peak.store(peak.to_bits(), Ordering::Relaxed);
    });
    let stop_run = Arc::clone(run);
    config.set_stop_callback(move |_device| {
        stop_run.running.store(false, Ordering::Release);
    });
    let device = Device::new(Some(context), &config).map_err(|error| error.to_string())?;
    let rate = device.sample_rate();
    run.sample_rate.store(rate, Ordering::Relaxed);
    let mut worker = Worker {
        processor: SampleProcessor::new(run, rate)?,
        pending_snippets: Vec::with_capacity(SNIPPET_PENDING),
        ids: Arc::clone(ids),
    };
    device.start().map_err(|error| error.to_string())?;
    let _ = ready.send(Ok(()));
    while run.running.load(Ordering::Acquire) {
        while let Some((first, host_us)) = periods.pop() {
            worker.processor.clock.observe(first, host_us);
        }
        worker.processor.refresh(run);
        let mut drained = 0;
        while let Some(sample) = samples.pop() {
            worker.handle(run, queues, &sample)?;
            drained += 1;
            if drained == 1024 {
                break;
            }
        }
        worker.snippets(run, queues);
        worker.processor.publish(run);
        if drained == 0 {
            std::thread::park_timeout(Duration::from_millis(1));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_with(settings: Settings) -> Arc<AudioRun> {
        Arc::new(AudioRun::new(
            AudioConfig::default(),
            Instant::now(),
            Arc::new(arc_swap::ArcSwap::from_pointee(settings)),
        ))
    }

    #[test]
    fn fr_shot_013_worker_tracks_peak_hold_session_max_and_live_threshold() {
        let run = run_with(Settings::default());
        let mut processor = SampleProcessor::new(&run, 48_000).expect("processor");
        let hold = || peak_dbfs(f32::from_bits(run.peak_hold.load(Ordering::Relaxed)));
        let max = || peak_dbfs(f32::from_bits(run.max_peak.load(Ordering::Relaxed)));
        // `value` at the first index of `range`, then a quiet 0.001 level.
        // Returns the number of candidates.
        let feed = |processor: &mut SampleProcessor, value: f32, range: std::ops::Range<u64>| {
            let first = range.start;
            range
                .filter_map(|index| {
                    let x = if index == first { value } else { 0.001 };
                    processor.process(&run, x, index)
                })
                .count()
        };
        // −30 dBFS default: a 0.02 (−34 dBFS) click does not trigger.
        assert_eq!(feed(&mut processor, 0.02, 0..10_000), 0);
        assert_eq!(feed(&mut processor, 0.5, 10_000..14_000), 1);
        assert!((hold() + 6.02).abs() < 0.01);
        // Quiet samples for one second: hold and max keep the transient.
        feed(&mut processor, 0.001, 14_000..58_000);
        assert!((hold() + 6.02).abs() < 0.01);
        // After the 1.5 s window only the quiet level remains held.
        feed(&mut processor, 0.001, 58_000..90_000);
        assert!((hold() + 60.0).abs() < 0.01);
        assert!((max() + 6.02).abs() < 0.01);
        processor.publish(&run);
        assert!(f64::from_bits(run.noise_floor.load(Ordering::Relaxed)).is_finite());
        // Live threshold via settings: −40 dBFS makes the same click a
        // candidate without restarting the worker.
        run.settings.store(Arc::new(
            Settings::default()
                .apply_patch(&json!({"audio": {"abs_threshold_db": -40.0}}))
                .expect("patch"),
        ));
        processor.refresh(&run);
        assert_eq!(feed(&mut processor, 0.02, 90_000..94_000), 1);
        // Reset clears both meters; the next sample starts them again.
        run.max_peak.store(0, Ordering::Relaxed);
        run.peak_resets.fetch_add(1, Ordering::Release);
        processor.refresh(&run);
        processor.process(&run, 0.01, 94_000);
        assert!((hold() + 40.0).abs() < 0.01);
        assert!((max() + 40.0).abs() < 0.01);
    }

    #[test]
    fn fr_cap_010_worker_maps_onsets_with_the_clock_model() {
        let run = run_with(Settings::default());
        let mut processor = SampleProcessor::new(&run, 48_000).expect("processor");
        // Before any period: nominal rate.
        assert_eq!(processor.onset_us(48_000), 1_000_000);
        // Periods stamped 2 ms late with ±0.3 ms jitter.
        for period in 0..400_u64 {
            let jitter = if period % 2 == 0 { 300 } else { -300 };
            processor.clock.observe(
                period * 256,
                2_000 + (period * 256 * 1_000_000 / 48_000) as i64 + jitter,
            );
        }
        assert!((processor.onset_us(48_000) - 1_002_000).abs() <= 50);
        processor.publish(&run);
        assert!(run.clock.load().residual_rms_us.expect("rms") < 400.0);
    }

    #[test]
    fn fr_shot_004_recent_trigger_decisions_keep_reasons_newest_first() {
        let service = AudioService::new();
        service.inject_candidate(FireMode::Dry, -10.0, Instant::now());
        for index in 0..25 {
            service.record_event(json!({"accepted": false, "reason": format!("r{index}")}));
        }
        let status = service.status();
        let recent = status["recent_events"].as_array().expect("recent");
        assert_eq!(recent.len(), RECENT_EVENTS);
        assert_eq!(recent[0]["reason"], "r24");
        assert_eq!(status["last_event"]["reason"], "r24");
        assert_eq!(status["timestamp_kind"], "clock_model");
    }

    #[test]
    fn fr_shot_013_live_threshold_and_peak_reset_require_running_capture() {
        let service = AudioService::new();
        assert!(service.set_threshold(-20.0).is_err());
        assert!(service.reset_peak().is_err());
        service.inject_candidate(FireMode::Dry, -10.0, Instant::now());
        service.set_threshold(-20.0).expect("live threshold");
        assert_eq!(service.status()["config"]["threshold_dbfs"], -20.0);
        assert!(service
            .set_threshold(-95.0)
            .expect_err("out of range")
            .contains("minimum"));
        assert_eq!(service.status()["config"]["threshold_dbfs"], -20.0);
        service.reset_peak().expect("reset");
        assert_eq!(service.status()["peak_resets"], 1);
        assert_eq!(service.status()["max_dbfs"], -120.0);
        assert_eq!(service.status()["peak_hold_window_ms"], 1500);
        service.stop();
        assert!(service.set_threshold(-20.0).is_err());
    }

    #[test]
    fn fr_shot_004_stopping_capture_invalidates_pending_candidates_across_restart() {
        let service = AudioService::new();
        service.inject_candidate(FireMode::Dry, -10.0, Instant::now());
        let old = service.pop_candidate().expect("candidate");
        assert!(old.is_active());
        service.stop();
        assert!(!old.is_active());
        service.inject_candidate(FireMode::Dry, -10.0, Instant::now());
        assert!(service.pop_candidate().expect("new candidate").is_active());
        assert!(!old.is_active());
        service.stop();
    }

    #[test]
    fn fr_shot_009_snippets_follow_the_policy_in_a_bounded_ring() {
        let service = AudioService::new();
        // accepted+rejected (default): both kept, decided before or after.
        service.push_snippet(1, vec![1, 2, 3]);
        service.record_event(json!({"id": 1, "accepted": false}));
        service.record_event(json!({"id": 2, "accepted": true}));
        service.push_snippet(2, vec![4]);
        assert!(service.has_snippet(1) && service.has_snippet(2));
        let wav = service.snippet_wav(1).expect("wav");
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(wav.len(), 44 + 6);
        assert_eq!(
            u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]),
            48_000
        );
        assert_eq!(i16::from_le_bytes([wav[44], wav[45]]), 1);
        // accepted only: rejected snippets are dropped on either order.
        service.apply_settings(Arc::new(
            Settings::default()
                .apply_patch(&json!({"audio": {"save_snippets": "accepted"}}))
                .expect("patch"),
        ));
        service.push_snippet(3, vec![0]);
        service.record_event(json!({"id": 3, "accepted": false}));
        service.record_event(json!({"id": 4, "accepted": false}));
        service.push_snippet(4, vec![0]);
        assert!(!service.has_snippet(3) && !service.has_snippet(4));
        assert!(service.snippet_wav(4).is_none());
        // The ring is bounded; evictions are counted.
        for id in 10..(10 + SNIPPET_RING as u64 + 3) {
            service.push_snippet(id, vec![0]);
            service.collect_snippets();
        }
        let status = service.status();
        assert_eq!(status["snippets"]["stored"], SNIPPET_RING);
        assert_eq!(status["snippets"]["evicted"], 5);
        assert!(!service.has_snippet(1));
    }

    #[test]
    fn fr_shot_005_fingerprint_trains_from_accepted_shots_per_fire_mode() {
        let service = AudioService::new();
        assert!(service.train_fingerprint(FireMode::Air, 5).is_err());
        for k in 0..12 {
            let features = Features {
                peak_db: -10.0,
                rise_ms: 0.2,
                decay_ms: 12.0 + f64::from(k % 3),
                crest: 8.0,
                centroid_hz: 4000.0 + 100.0 * f64::from(k % 4),
                bands_db: [Some(-25.0), Some(-12.0), Some(-6.0), Some(-5.0), Some(-5.0)],
                ..Features::default()
            };
            service.remember_accepted(FireMode::Air, features);
        }
        assert_eq!(service.status()["training_shots"]["air"], TRAINING_SHOTS);
        let print = service
            .train_fingerprint(FireMode::Air, 5)
            .expect("trained");
        assert_eq!(print.shots, 5);
        assert!(service.fingerprint(FireMode::Air).is_some());
        assert!(service.fingerprint(FireMode::Dry).is_none());
        assert_eq!(service.status()["fingerprints"]["air"]["shots"], 5);
        assert!(service.train_fingerprint(FireMode::Air, 11).is_err());
        assert!(service.delete_fingerprint(FireMode::Air));
        assert!(!service.delete_fingerprint(FireMode::Air));
    }

    #[test]
    fn fr_shot_007_start_config_writes_through_to_settings() {
        let config = AudioConfig {
            threshold_dbfs: -24.0,
            refractory_ms: 700,
            av_offset_ms: 12.5,
            ..AudioConfig::default()
        };
        let patch = config.settings_patch().expect("patch");
        let settings = Settings::default().apply_patch(&patch).expect("valid");
        assert_eq!(settings.audio.abs_threshold_db, -24.0);
        assert_eq!(settings.audio.refractory_ms, 700);
        assert_eq!(settings.av_offset_us, 12_500);
        let back = AudioConfig::from_settings("x", FireMode::Air, &settings);
        assert_eq!(back.av_offset_ms, 12.5);
        assert!(AudioConfig {
            av_offset_ms: 250.0,
            ..AudioConfig::default()
        }
        .settings_patch()
        .is_err());
        assert!(AudioConfig {
            threshold_dbfs: -90.0,
            ..AudioConfig::default()
        }
        .settings_patch()
        .is_err());
    }
}
