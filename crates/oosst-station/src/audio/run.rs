//! The shared state of one capture run: the threads of the capture write it
//! with atomics, and the HTTP side reads it (A4).

use super::{callback_thread::CallbackThread, config::AudioConfig, input::Listed};
use oosst_core::audio::{clock::ClockStats, onset::DetectorStats};
use oosst_core::devices::identity::{is_monitor, MicReason};
use oosst_core::settings::Settings;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Instant;

/// The loss reason when the default input records an output (FR-CAP-015).
pub(super) const MONITOR_IS_DEFAULT: &str = "Microphone lost: the computer has no default \
    microphone and uses the sound of its speakers. Connect or select a microphone";

pub(super) struct AudioRun {
    pub(super) config: AudioConfig,
    /// Station clock zero of `onset_us` (shared by all runs).
    pub(super) epoch: Instant,
    pub(super) settings: Arc<arc_swap::ArcSwap<Settings>>,
    pub(super) running: AtomicBool,
    pub(super) sample_rate: AtomicU32,
    pub(super) captured: AtomicU64,
    pub(super) dropped: AtomicU64,
    /// Samples that the DSP worker handled (the end of `replay`,
    /// FR-DATA-009).
    pub(super) processed: AtomicU64,
    pub(super) period_drops: AtomicU64,
    pub(super) candidates: AtomicU64,
    pub(super) event_overruns: AtomicU64,
    pub(super) snippet_drops: AtomicU64,
    /// Envelope records lost in a full queue (A10).
    pub(super) envelope_drops: AtomicU64,
    pub(super) peak: AtomicU32,
    pub(super) last_trigger: AtomicU32,
    /// Largest |sample| within `PEAK_HOLD_WINDOW_US` (f32 bits).
    pub(super) peak_hold: AtomicU32,
    /// Largest |sample| since capture start or the last reset (f32 bits).
    /// Non-negative f32 bit patterns order like their values, so
    /// `fetch_max` on the bits is a lock-free float maximum.
    pub(super) max_peak: AtomicU32,
    /// Incremented by a reset request; the worker clears its hold window
    /// when it sees a new value.
    pub(super) peak_resets: AtomicU64,
    /// Noise floor and effective trigger level, dBFS (f64 bits; NaN =
    /// unknown).
    pub(super) noise_floor: AtomicU64,
    pub(super) trigger_level: AtomicU64,
    /// Latest clock and detector diagnostics (copied once per block).
    pub(super) clock: arc_swap::ArcSwap<ClockStats>,
    pub(super) detector: arc_swap::ArcSwap<DetectorStats>,
    pub(super) error: RwLock<Option<String>>,
    /// The input that was opened and why (FR-CAP-009).
    pub(super) input: RwLock<Option<Value>>,
    /// Why the native input was opened; `None` for the simulator.
    pub(super) input_reason: RwLock<Option<MicReason>>,
    /// The server id of the input that gives the sound (FR-CAP-014).
    pub(super) source: RwLock<Option<String>>,
    /// The first microphone `{id, name}` that the system used. A run after a
    /// loss takes it from the run before the loss.
    pub(super) first_used: OnceLock<Value>,
    /// The selected camera at the open, for `auto` (FR-CAP-009).
    pub(super) camera: Option<Arc<oosst_core::devices::identity::DeviceIdentity>>,
    /// True after the input opened and capture started.
    pub(super) opened: AtomicBool,
    /// µs after `epoch` of the newest audio (for the detection time).
    pub(super) last_data_us: AtomicI64,
    /// Channels of the opened input and the channel that `audio.channel_mode`
    /// `max` uses (docs/09 §2). The simulated microphone has 1 channel.
    pub(super) input_channels: AtomicU32,
    pub(super) selected_channel: AtomicU32,
    /// The overruns of the station before this run (`input_overruns`). Only
    /// an ALSA input sets it.
    pub(super) overruns_before: OnceLock<u64>,
    /// The thread of the audio callback of a real microphone (NFR-PERF-011).
    pub(super) callback_thread: CallbackThread,
    /// A test sets it to stop the worker with a panic.
    #[cfg(test)]
    pub(super) fault: AtomicBool,
}

impl AudioRun {
    pub(super) fn new(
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
            source: RwLock::new(None),
            first_used: OnceLock::new(),
            camera: None,
            opened: AtomicBool::new(false),
            last_data_us: AtomicI64::new(i64::MIN),
            input_channels: AtomicU32::new(1),
            selected_channel: AtomicU32::new(0),
            overruns_before: OnceLock::new(),
            callback_thread: CallbackThread::default(),
            #[cfg(test)]
            fault: AtomicBool::new(false),
        }
    }
}

impl AudioRun {
    /// How often the sound card dropped sound in this run, because the
    /// capture thread was late (A10). `None` when the audio library does not
    /// tell it: a sound server, Windows, and the simulated microphone.
    #[cfg(target_os = "linux")]
    pub(super) fn input_overruns(&self) -> Option<u64> {
        let before = self.overruns_before.get()?;
        Some(super::alsa_read::overruns().saturating_sub(*before))
    }

    /// See the Linux variant.
    #[cfg(not(target_os = "linux"))]
    pub(super) fn input_overruns(&self) -> Option<u64> {
        self.overruns_before.get().copied()
    }

    /// Keeps the server id of the input that gives the sound (FR-CAP-014).
    pub(super) fn observe_source(&self, source: Option<String>) {
        let mut last = self
            .source
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // The stream has no input for a short time during a move.
        if source.is_some() {
            *last = source;
        }
    }

    pub(super) fn source(&self) -> Option<String> {
        self.source
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Puts the microphone that the system uses for its default input into
    /// the status (FR-CAP-014). A selected input and the camera microphone
    /// have their own name, and the sound server does not move them.
    ///
    /// # Errors
    /// The loss reason, when the system uses the sound of an output as its
    /// default input (FR-CAP-015).
    pub(super) fn name_default_input(&self, listed: &Listed) -> Result<(), &'static str> {
        let reason = *self
            .input_reason
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !matches!(
            reason,
            Some(MicReason::SystemDefault | MicReason::NoCameraMicrophone)
        ) {
            return Ok(());
        }
        let used = listed.used(self.source().as_deref());
        if used["name"].as_str().is_some_and(is_monitor) {
            return Err(MONITOR_IS_DEFAULT);
        }
        let mut input = self
            .input
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(input) = input.as_mut() else {
            return Ok(());
        };
        if input["device"] == used {
            return Ok(());
        }
        tracing::info!(former = %input["device"], used = %used, "Microphone of the system default input");
        // The microphone at the start of the capture stays the reference, so
        // a move back ends the banner of the UI.
        let moved_from = if used.is_null() {
            None
        } else {
            let first = self.first_used.get_or_init(|| used.clone());
            (first["id"] != used["id"]).then(|| first.clone())
        };
        input["moved_from"] = moved_from.unwrap_or(Value::Null);
        input["device"] = used;
        Ok(())
    }
}

pub(super) fn finite_or_null(bits: &AtomicU64) -> Value {
    let value = f64::from_bits(bits.load(Ordering::Relaxed));
    if value.is_finite() {
        json!(value)
    } else {
        Value::Null
    }
}

/// Stops a run because its device stopped, and keeps the reason. A stop
/// that the station requested (running is already false) keeps no error.
pub(super) fn device_stopped(run: &AudioRun, reason: &str) {
    // The worker ends when `running` is false, and then it reads the reason:
    // without one it reports no loss (FR-CAP-008). So the lock comes first.
    let mut error = run
        .error
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if run.running.swap(false, Ordering::AcqRel) {
        *error = Some(reason.to_owned());
    }
}
