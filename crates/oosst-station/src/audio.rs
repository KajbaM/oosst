use crossbeam_queue::ArrayQueue;
use miniaudio::{Context, Device, DeviceConfig, DeviceType, Format};
use oosst_core::audio::{
    peak_dbfs, PeakHold, ThresholdDetector, ThresholdSettings, PEAK_HOLD_WINDOW_US,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
        Arc, Mutex, RwLock,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct AudioConfig {
    pub device_id: String,
    #[serde(flatten)]
    pub detector: ThresholdSettings,
    pub av_offset_ms: f64,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            device_id: "default".to_owned(),
            detector: ThresholdSettings::default(),
            av_offset_ms: 0.0,
        }
    }
}

#[derive(Clone)]
pub struct SoundCandidate {
    pub at: Instant,
    pub level_dbfs: f64,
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
    at: Instant,
}

struct AudioRun {
    config: AudioConfig,
    running: AtomicBool,
    sample_rate: AtomicU32,
    captured: AtomicU64,
    dropped: AtomicU64,
    candidates: AtomicU64,
    event_overruns: AtomicU64,
    peak: AtomicU32,
    last_trigger: AtomicU32,
    /// Live trigger level (f64 bits); the DSP worker applies changes on its
    /// next sample, so calibration never restarts capture (FR-SHOT-013).
    threshold_dbfs: AtomicU64,
    /// Largest |sample| within `PEAK_HOLD_WINDOW_US` (f32 bits).
    peak_hold: AtomicU32,
    /// Largest |sample| since capture start or the last reset (f32 bits).
    /// Non-negative f32 bit patterns order like their values, so
    /// `fetch_max` on the bits is a lock-free float maximum.
    max_peak: AtomicU32,
    /// Incremented by a reset request; the worker clears its hold window
    /// when it sees a new value.
    peak_resets: AtomicU64,
    error: RwLock<Option<String>>,
}

impl AudioRun {
    fn new(config: AudioConfig) -> Self {
        Self {
            running: AtomicBool::new(true),
            sample_rate: AtomicU32::new(0),
            captured: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            candidates: AtomicU64::new(0),
            event_overruns: AtomicU64::new(0),
            peak: AtomicU32::new(0),
            last_trigger: AtomicU32::new(0),
            threshold_dbfs: AtomicU64::new(config.detector.threshold_dbfs.to_bits()),
            peak_hold: AtomicU32::new(0),
            max_peak: AtomicU32::new(0),
            peak_resets: AtomicU64::new(0),
            config,
            error: RwLock::new(None),
        }
    }

    fn current_config(&self) -> AudioConfig {
        let mut config = self.config.clone();
        config.detector.threshold_dbfs =
            f64::from_bits(self.threshold_dbfs.load(Ordering::Relaxed));
        config
    }
}

/// Per-sample DSP state of the capture worker (not the audio callback):
/// threshold detection, live threshold changes and the peak-hold meter.
/// It only touches atomics shared with the HTTP side (A4).
struct SampleProcessor {
    detector: ThresholdDetector,
    rate: u64,
    hold: PeakHold,
    applied_threshold: u64,
    applied_resets: u64,
    published_hold: f32,
    last_publish_index: u64,
}

/// Samples between peak-hold publications when the level is falling
/// (5 ms at 48 kHz); a rising level is published immediately.
const HOLD_PUBLISH_SAMPLES: u64 = 240;

impl SampleProcessor {
    fn new(run: &AudioRun, rate: u32) -> Result<Self, String> {
        Ok(Self {
            detector: ThresholdDetector::new(run.config.detector, rate)?,
            rate: u64::from(rate.max(1)),
            hold: PeakHold::new(PEAK_HOLD_WINDOW_US)?,
            applied_threshold: run.config.detector.threshold_dbfs.to_bits(),
            applied_resets: 0,
            published_hold: 0.0,
            last_publish_index: 0,
        })
    }

    /// Returns whether this sample triggers a shot candidate.
    fn process(&mut self, run: &AudioRun, value: f32, index: u64) -> bool {
        let threshold = run.threshold_dbfs.load(Ordering::Relaxed);
        if threshold != self.applied_threshold {
            // Validated by `AudioService::set_threshold` before it is stored.
            let _ = self.detector.set_threshold_dbfs(f64::from_bits(threshold));
            self.applied_threshold = threshold;
        }
        let resets = run.peak_resets.load(Ordering::Acquire);
        if resets != self.applied_resets {
            self.applied_resets = resets;
            self.hold.clear();
            self.published_hold = 0.0;
            run.peak_hold.store(0, Ordering::Relaxed);
        }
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
        self.detector.process(value, index)
    }
}

/// Trigger decisions kept for the status and diagnostics.
const RECENT_EVENTS: usize = 10;

pub struct AudioService {
    last_event: RwLock<Value>,
    /// The latest trigger decisions, newest first (A10: rejected sounds
    /// are visible with their reason).
    recent_events: RwLock<std::collections::VecDeque<Value>>,
    current: RwLock<Option<Arc<AudioRun>>>,
    worker: Mutex<Option<JoinHandle<()>>>,
    candidates: Arc<ArrayQueue<SoundCandidate>>,
}

impl AudioService {
    pub fn new() -> Self {
        Self {
            current: RwLock::new(None),
            worker: Mutex::new(None),
            candidates: Arc::new(ArrayQueue::new(256)),
            last_event: RwLock::new(Value::Null),
            recent_events: RwLock::new(std::collections::VecDeque::new()),
        }
    }

    pub fn status(&self) -> Value {
        let current = self
            .current
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(run) = current.as_ref() else {
            return json!({"running":false,"config":AudioConfig::default()});
        };
        json!({
            "running":run.running.load(Ordering::Acquire), "config":run.current_config(),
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
            "timestamp_kind":"callback_estimate",
            "last_event":*self.last_event.read().unwrap_or_else(std::sync::PoisonError::into_inner),
            "recent_events":*self.recent_events.read().unwrap_or_else(std::sync::PoisonError::into_inner),
            "error":*run.error.read().unwrap_or_else(std::sync::PoisonError::into_inner),
        })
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
    /// `audio.abs_threshold_db` (A3).
    pub fn set_threshold(&self, threshold_dbfs: f64) -> Result<(), String> {
        let run = self.active_run()?;
        ThresholdSettings {
            threshold_dbfs,
            ..run.config.detector
        }
        .validate()?;
        run.threshold_dbfs
            .store(threshold_dbfs.to_bits(), Ordering::Relaxed);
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

    #[cfg(test)]
    pub fn inject_threshold_sample(&self, value: f32, at: Instant) {
        let config = AudioConfig::default();
        let mut detector = ThresholdDetector::new(config.detector, 48_000).expect("test detector");
        if detector.process(value, 0) {
            let run = Arc::new(AudioRun::new(config));
            *self.current.write().expect("audio") = Some(Arc::clone(&run));
            assert!(self
                .candidates
                .push(SoundCandidate {
                    at,
                    level_dbfs: peak_dbfs(value.abs()),
                    run,
                })
                .is_ok());
        }
    }

    pub fn record_event(&self, event: Value) {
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

    pub fn start(&self, config: AudioConfig) -> Result<(), String> {
        config.detector.validate()?;
        if !config.av_offset_ms.is_finite() || !(-200.0..=200.0).contains(&config.av_offset_ms) {
            return Err("A/V offset must be between -200 and 200 ms".to_owned());
        }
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
        let run = Arc::new(AudioRun::new(config));
        *self
            .current
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::clone(&run));
        let candidates = Arc::clone(&self.candidates);
        let (ready, result) = std::sync::mpsc::sync_channel(1);
        *worker = Some(std::thread::spawn(move || {
            if let Err(error) = capture(&run, &candidates, &ready) {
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

fn capture(
    run: &Arc<AudioRun>,
    candidates: &ArrayQueue<SoundCandidate>,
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
    let callback_samples = Arc::clone(&samples);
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
        let mut peak = 0.0_f32;
        for (index, value) in values.iter().copied().enumerate() {
            if value.is_finite() {
                peak = peak.max(value.abs());
            }
            let sample = AudioSample {
                value,
                index: first + index as u64,
                at: first_at + Duration::from_nanos(index as u64 * 1_000_000_000 / rate),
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
    let mut processor = SampleProcessor::new(run, rate)?;
    device.start().map_err(|error| error.to_string())?;
    let _ = ready.send(Ok(()));
    while run.running.load(Ordering::Acquire) {
        let Some(sample) = samples.pop() else {
            std::thread::park_timeout(Duration::from_millis(1));
            continue;
        };
        if processor.process(run, sample.value, sample.index) {
            run.candidates.fetch_add(1, Ordering::Relaxed);
            run.last_trigger
                .store(sample.value.abs().to_bits(), Ordering::Relaxed);
            let offset = Duration::from_secs_f64(run.config.av_offset_ms.abs() / 1000.0);
            let at = if run.config.av_offset_ms >= 0.0 {
                sample.at + offset
            } else {
                sample.at.checked_sub(offset).unwrap_or(sample.at)
            };
            if candidates
                .push(SoundCandidate {
                    at,
                    level_dbfs: peak_dbfs(sample.value.abs()),
                    run: Arc::clone(run),
                })
                .is_err()
            {
                run.event_overruns.fetch_add(1, Ordering::Relaxed);
                run.running.store(false, Ordering::Release);
                return Err("Audio candidate queue overflow; capture stopped".to_owned());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_shot_013_worker_tracks_peak_hold_session_max_and_live_threshold() {
        let run = AudioRun::new(AudioConfig::default());
        let mut processor = SampleProcessor::new(&run, 48_000).expect("processor");
        let hold = || peak_dbfs(f32::from_bits(run.peak_hold.load(Ordering::Relaxed)));
        let max = || peak_dbfs(f32::from_bits(run.max_peak.load(Ordering::Relaxed)));
        // -30 dBFS default: a 0.02 (-34 dBFS) sample does not trigger.
        assert!(!processor.process(&run, 0.02, 0));
        assert!(processor.process(&run, 0.5, 1));
        assert!((hold() + 6.02).abs() < 0.01);
        // Quiet samples for one second: hold and max keep the transient.
        for index in 2..48_000 {
            processor.process(&run, 0.001, index);
        }
        assert!((hold() + 6.02).abs() < 0.01);
        // After the 1.5 s window only the quiet level remains held.
        for index in 48_000..80_000 {
            processor.process(&run, 0.001, index);
        }
        assert!((hold() + 60.0).abs() < 0.01);
        assert!((max() + 6.02).abs() < 0.01);
        // Live threshold: -40 dBFS makes the same 0.02 sample a trigger.
        run.threshold_dbfs
            .store((-40.0_f64).to_bits(), Ordering::Relaxed);
        assert!(processor.process(&run, 0.02, 200_000));
        // Reset clears both meters; the next sample starts them again.
        run.max_peak.store(0, Ordering::Relaxed);
        run.peak_resets.fetch_add(1, Ordering::Release);
        processor.process(&run, 0.01, 200_001);
        assert!((hold() + 40.0).abs() < 0.01);
        assert!((max() + 40.0).abs() < 0.01);
    }

    #[test]
    fn fr_shot_004_recent_trigger_decisions_keep_reasons_newest_first() {
        let service = AudioService::new();
        service.inject_threshold_sample(0.2, Instant::now());
        for index in 0..12 {
            service.record_event(json!({"accepted": false, "reason": format!("r{index}")}));
        }
        let status = service.status();
        let recent = status["recent_events"].as_array().expect("recent");
        assert_eq!(recent.len(), RECENT_EVENTS);
        assert_eq!(recent[0]["reason"], "r11");
        assert_eq!(status["last_event"]["reason"], "r11");
    }

    #[test]
    fn fr_shot_013_live_threshold_and_peak_reset_require_running_capture() {
        let service = AudioService::new();
        assert!(service.set_threshold(-20.0).is_err());
        assert!(service.reset_peak().is_err());
        service.inject_threshold_sample(0.2, Instant::now());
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
        let service = super::AudioService::new();
        service.inject_threshold_sample(0.2, std::time::Instant::now());
        let old = service.pop_candidate().expect("candidate");
        assert!(old.is_active());
        service.stop();
        assert!(!old.is_active());
        service.inject_threshold_sample(0.2, std::time::Instant::now());
        assert!(service.pop_candidate().expect("new candidate").is_active());
        assert!(!old.is_active());
        service.stop();
    }
}
