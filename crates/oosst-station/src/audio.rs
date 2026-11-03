use crossbeam_queue::ArrayQueue;
use miniaudio::{Context, Device, DeviceConfig, DeviceType, Format};
use oosst_core::audio::{peak_dbfs, ThresholdDetector, ThresholdSettings};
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
    error: RwLock<Option<String>>,
}

impl AudioRun {
    fn new(config: AudioConfig) -> Self {
        Self {
            config,
            running: AtomicBool::new(true),
            sample_rate: AtomicU32::new(0),
            captured: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            candidates: AtomicU64::new(0),
            event_overruns: AtomicU64::new(0),
            peak: AtomicU32::new(0),
            last_trigger: AtomicU32::new(0),
            error: RwLock::new(None),
        }
    }
}

pub struct AudioService {
    last_event: RwLock<Value>,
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
            "running":run.running.load(Ordering::Acquire), "config":run.config,
            "sample_rate":run.sample_rate.load(Ordering::Relaxed), "channels":1,
            "captured_samples":run.captured.load(Ordering::Relaxed),
            "dropped_samples":run.dropped.load(Ordering::Relaxed),
            "candidates":run.candidates.load(Ordering::Relaxed),
            "event_overruns":run.event_overruns.load(Ordering::Relaxed),
            "level_dbfs":peak_dbfs(f32::from_bits(run.peak.load(Ordering::Relaxed))),
            "last_trigger_dbfs":peak_dbfs(f32::from_bits(run.last_trigger.load(Ordering::Relaxed))),
            "timestamp_kind":"callback_estimate",
            "last_event":*self.last_event.read().unwrap_or_else(std::sync::PoisonError::into_inner),
            "error":*run.error.read().unwrap_or_else(std::sync::PoisonError::into_inner),
        })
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
        config.detector.validate().map_err(str::to_owned)?;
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
    let mut detector = ThresholdDetector::new(run.config.detector, rate).map_err(str::to_owned)?;
    device.start().map_err(|error| error.to_string())?;
    let _ = ready.send(Ok(()));
    while run.running.load(Ordering::Acquire) {
        let Some(sample) = samples.pop() else {
            std::thread::park_timeout(Duration::from_millis(1));
            continue;
        };
        if detector.process(sample.value, sample.index) {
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
