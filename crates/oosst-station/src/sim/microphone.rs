//! The simulated microphone (FR-CAP-011, docs/14 §8.4, docs/19 §4.3).
//!
//! A thread produces the scenario PCM in real time, one period of
//! [`PERIOD`] samples at a time, and gives each period to the audio
//! service's capture sink with the host instant of its first sample. The
//! audio service then runs the same worker as for a real microphone: the
//! clock model, the onset detector and the snippets.
//!
//! Faults: during an `audio_dropout` window the periods are lost (the
//! service's sample index does not advance, like a real overrun). After a
//! `clock_jump` the host instants of the periods jump, so the clock model
//! must detect the jump and resynchronise.

use super::{sleep_until, SimDevices};
use oosst_core::simulator::scenario::{clock_jump_us, in_fault, FaultDevice};
use oosst_core::simulator::sound::{event_sound, MicSynth};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::JoinHandle,
    time::Instant,
};

/// Samples per period (the miniaudio period of the native capture).
pub const PERIOD: usize = 256;

/// The running microphone thread. Dropping it stops the thread.
pub struct SimMicrophone {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for SimMicrophone {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Starts the microphone. `deliver` gets each period and the host instant
/// of its first sample; it must not block (A4).
pub fn start(
    simulator: Arc<SimDevices>,
    mut deliver: impl FnMut(&[f32], Instant) + Send + 'static,
) -> SimMicrophone {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    let thread = std::thread::spawn(move || {
        let mut consumed = simulator.events().len();
        let mut mic = MicSynth::new(&simulator.scenario, &simulator.sounds());
        mic.seek(mic.sample_at_us(simulator.now_us()));
        let mut block = vec![0.0_f32; PERIOD];
        loop {
            let events = simulator.events();
            for event in events.iter().skip(consumed) {
                if let Some(sound) = event_sound(event) {
                    mic.add(sound);
                }
            }
            consumed = events.len();
            let first = mic.position();
            let end_us = libm::ceil(mic.us_at_sample(first + PERIOD as u64)) as i64;
            if !sleep_until(simulator.instant_at(end_us), || {
                stopped.load(Ordering::Acquire)
            }) {
                return;
            }
            mic.fill(&mut block);
            let first_us = libm::round(mic.us_at_sample(first)) as i64;
            if in_fault(&events, first_us, FaultDevice::Microphone) {
                simulator
                    .stats
                    .audio_samples_lost
                    .fetch_add(PERIOD as u64, Ordering::Relaxed);
                continue;
            }
            let host_us = first_us + clock_jump_us(&events, first_us);
            simulator
                .stats
                .audio_periods
                .fetch_add(1, Ordering::Relaxed);
            deliver(&block, simulator.instant_at(host_us));
        }
    });
    SimMicrophone {
        stop,
        thread: Some(thread),
    }
}
