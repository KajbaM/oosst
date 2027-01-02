//! The capture of one input: the audio callback, the worker thread and the
//! watchdog (docs/09 §2, FR-CAP-008, NFR-REL-003).

#[cfg(target_os = "linux")]
use super::alsa_read;
use super::{
    input,
    processor::SampleProcessor,
    run::{device_stopped, AudioRun},
    snippets::SnippetData,
    source, EnvelopeRecord, SoundCandidate,
};
use crossbeam_queue::ArrayQueue;
use miniaudio::{Context, Device, DeviceConfig, DeviceType, Format};
use oosst_core::audio::{channels::ChannelSelector, Candidate, SnippetStatus};
use oosst_core::settings::SaveSnippets;
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// No audio for this time means that the input is lost. Periods are at
/// most about 20 ms, so this detects a loss within 1 s (NFR-REL-003).
pub const WATCHDOG: Duration = Duration::from_millis(500);

/// The longest wait for the first audio after an open.
pub(super) const FIRST_AUDIO_TIMEOUT: Duration = Duration::from_millis(1500);

/// The time between two questions for the input that gives the sound
/// (FR-CAP-014).
const SOURCE_INTERVAL: Duration = Duration::from_secs(1);

/// The error of a capture that ended with a panic of the DSP worker.
pub(super) const WORKER_FAULT: &str =
    "Microphone lost: the audio worker stopped after an internal error";

pub(super) struct AudioSample {
    pub(super) value: f32,
    pub(super) index: u64,
}

/// Snippet requests the worker tracks at once.
pub(super) const SNIPPET_PENDING: usize = 16;

/// Gives a panic of `run` as [`WORKER_FAULT`]. A worker that ended with a
/// panic would leave a run that looks active and finds no sound; as a lost
/// microphone, the supervisor opens the input again (FR-CAP-008).
pub(super) fn without_panic(run: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
        .unwrap_or_else(|_| Err(WORKER_FAULT.to_owned()))
}

pub(super) struct WorkerQueues {
    pub(super) candidates: Arc<ArrayQueue<SoundCandidate>>,
    pub(super) snippets: Arc<ArrayQueue<SnippetData>>,
    pub(super) envelope: Arc<ArrayQueue<EnvelopeRecord>>,
    /// The `record-raw` tap (FR-DATA-009), or none.
    pub(super) recorder: Arc<arc_swap::ArcSwapOption<crate::recording::RecorderTap>>,
}

/// The DSP worker: drains the callback queues and runs the detector.
pub(super) struct Worker {
    pub(super) processor: SampleProcessor,
    pub(super) envelope: oosst_core::audio::dsp::EnvelopeDecimator,
    pub(super) pending_snippets: Vec<(u64, u64)>,
    pub(super) ids: Arc<AtomicU64>,
    /// The complete candidates that wait for the clock model.
    pub(super) waiting: Vec<(u64, Candidate)>,
}

impl Worker {
    pub(super) fn handle(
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
        if run.settings.load().audio.save_snippets != SaveSnippets::Off {
            if self.pending_snippets.len() < SNIPPET_PENDING {
                self.pending_snippets.push((id, candidate.onset_index));
            } else {
                run.snippet_drops.fetch_add(1, Ordering::Relaxed);
            }
        }
        self.waiting.push((id, candidate));
        self.release(run, queues)
    }

    /// Gives the complete candidates to the decision when the clock model
    /// is sure of their time (FR-CAP-010). After lost sound it is sure after
    /// about 0.1 s.
    pub(super) fn release(
        &mut self,
        run: &Arc<AudioRun>,
        queues: &WorkerQueues,
    ) -> Result<(), String> {
        if self.waiting.is_empty() || !self.processor.clock.is_settled() {
            return Ok(());
        }
        self.release_all(run, queues)
    }

    /// Gives all complete candidates to the decision, also at the end of the
    /// capture, when no later stamp can change their time.
    pub(super) fn release_all(
        &mut self,
        run: &Arc<AudioRun>,
        queues: &WorkerQueues,
    ) -> Result<(), String> {
        for (id, candidate) in self.waiting.drain(..) {
            let onset_us = self.processor.onset_us(candidate.onset_index);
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
        }
        Ok(())
    }

    /// Extracts finished snippets (pure core function) and hands them over.
    pub(super) fn snippets(&mut self, run: &AudioRun, queues: &WorkerQueues) {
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
pub(super) struct PeriodSink {
    pub(super) run: Arc<AudioRun>,
    pub(super) samples: Arc<ArrayQueue<AudioSample>>,
    pub(super) periods: Arc<ArrayQueue<(u64, i64)>>,
}

impl PeriodSink {
    /// The free space of the sample ring, in samples.
    pub(super) fn free_samples(&self) -> usize {
        self.samples.capacity() - self.samples.len()
    }

    /// The dataset microphone of `replay` and the simulated microphone in
    /// record mode (FR-DATA-009) wait until the rings have space for a
    /// period of `samples`, in steps of 1 ms, while the capture runs. The audio callback of a real microphone never
    /// calls it (A4).
    pub(super) fn wait_for_space(&self, samples: usize) {
        while (self.free_samples() < samples || self.periods.is_full())
            && self.run.running.load(Ordering::Acquire)
        {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    pub(super) fn push(&self, values: &[f32], first_at: Instant) {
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
pub(super) const MONO_CHUNK: usize = 1024;

/// The requested device buffer, µs.
pub fn requested_buffer_us() -> u64 {
    u64::from(PERIOD_FRAMES * PERIODS) * 1_000_000 / u64::from(CAPTURE_RATE)
}

/// Opens the native input (not started) through miniaudio. The input is
/// chosen by the preference and fallback rules (FR-CAP-009).
pub(super) fn open_native(
    run: &Arc<AudioRun>,
    sink: PeriodSink,
    camera: Option<&oosst_core::devices::identity::DeviceIdentity>,
) -> Result<Device, String> {
    #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
    let mut context = Context::new(&[], None).map_err(|error| error.to_string())?;
    // A removed USB microphone must end the capture (FR-CAP-008).
    #[cfg(target_os = "linux")]
    if alsa_read::end_after_loss(&mut context) {
        let _ = run.overruns_before.set(alsa_read::overruns());
    }
    let mut config = DeviceConfig::new(DeviceType::Capture);
    let resolved = input::resolve(&context, &run.config.device_id, camera)?;
    *run.input
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(resolved.to_json());
    *run.input_reason
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(resolved.reason);
    if let Some(device) = &resolved.device {
        config.capture_mut().set_device_id(Some(device.clone()));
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
        channel_run.callback_thread.tell();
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
    let device = Device::new(Some(context), &config)
        .map_err(|error| input::open_error(error, std::env::consts::OS))?;
    run.observe_source(source::current(&device));
    run.name_default_input(&resolved.listed)?;
    // After the open: a lost input is tried each second.
    tracing::info!(
        selection = run.config.device_id,
        input = resolved.name,
        reason = ?resolved.reason,
        "Audio input selected"
    );
    Ok(device)
}

/// The open input of a capture for [`watch`].
pub(super) struct OpenInput<'a> {
    /// `None` for a simulated microphone.
    native: Option<&'a Device>,
    /// The loss of the audio ends the capture (NFR-REL-003).
    watchdog: bool,
}

pub(super) fn capture(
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
        waiting: Vec::new(),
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
    let input = OpenInput {
        native: native.as_ref(),
        watchdog,
    };
    let result =
        without_panic(|| watch(run, queues, link, &samples, &periods, &mut worker, &input));
    let result = result.and(worker.release_all(run, queues));
    end_capture(run, link, result, move || {
        drop(simulated_input);
        drop(native);
    })
}

/// Ends a capture after its input opened (FR-CAP-008). A loss goes to the
/// device link first; then `close` closes the input. The close of a removed
/// WASAPI input can block for about 2 s, so a report after the close is too
/// late for the 1 s limit. A requested stop leaves no error and no report.
pub(super) fn end_capture(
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
pub(super) fn watch(
    run: &Arc<AudioRun>,
    queues: &WorkerQueues,
    link: &crate::device_link::DeviceLink,
    samples: &ArrayQueue<AudioSample>,
    periods: &ArrayQueue<(u64, i64)>,
    worker: &mut Worker,
    input: &OpenInput<'_>,
) -> Result<(), String> {
    let opened_at = Instant::now();
    let mut source_at = opened_at;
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
            if input.watchdog && now.saturating_duration_since(since) > limit {
                return Err(format!(
                    "Microphone lost: no audio for {} ms",
                    limit.as_millis()
                ));
            }
        }
        if let Some(device) = input.native {
            run.callback_thread.raise_new();
            if now.saturating_duration_since(source_at) >= SOURCE_INTERVAL {
                source_at = now;
                run.observe_source(source::current(device));
            }
        }
        while let Some((first, host_us)) = periods.pop() {
            worker.processor.clock.observe(first, host_us);
        }
        worker.release(run, queues)?;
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
