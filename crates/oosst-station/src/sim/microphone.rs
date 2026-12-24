//! The simulated microphone (FR-CAP-011, docs/14 §8.4, docs/19 §4.3).
//!
//! A thread produces the scenario PCM in real time, one period of
//! [`PERIOD`] samples at a time, and gives each period to the audio
//! service's capture sink with the host instant of its first sample. The
//! audio service then runs the same worker as for a real microphone: the
//! clock model, the onset detector and the snippets.
//!
//! In the record mode of `record-raw --simulate` (FR-DATA-009) the camera
//! clock paces the microphone too: a period does not start after the newest
//! frame of the simulated camera, so the audio does not run ahead of a slow
//! vision thread. A live session never waits for the camera (A4).
//!
//! Faults: during an `audio_dropout` window the periods are lost (the
//! service's sample index does not advance, like a real overrun). After a
//! `clock_jump` the host instants of the periods jump, so the clock model
//! must detect the jump and resynchronise. A `microphone_disconnect`
//! window stops the open input with an error (like the stop callback of a
//! removed USB microphone), and the input cannot be opened until the
//! window ends (FR-CAP-008).

use super::{sleep_until, SimDevices};
use oosst_core::simulator::scenario::{clock_jump_us, in_fault, FaultDevice};
use oosst_core::simulator::sound::{event_sound, injected_sound, MicSynth};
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
/// of its first sample; it must not block (A4), except for the dataset of
/// `replay` and for the record mode of `record-raw --simulate`, which drop
/// no sample (FR-DATA-009). `lost` gets the reason
/// when a disconnect fault stops the input. Fails during a disconnect
/// fault.
pub fn start(
    simulator: Arc<SimDevices>,
    mut deliver: impl FnMut(&[f32], Instant) + Send + 'static,
    lost: impl FnOnce(&str) + Send + 'static,
) -> Result<SimMicrophone, String> {
    if !simulator.microphone_connected() {
        return Err(
            "Microphone lost: the simulated microphone is disconnected (scenario fault)".to_owned(),
        );
    }
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    if let Some(playback) = simulator.playback.clone() {
        let thread = std::thread::Builder::new()
            .name("sim-mic-play".to_owned())
            .spawn(move || {
                play_dataset(&simulator, &playback, &mut deliver, || {
                    stopped.load(Ordering::Acquire)
                });
            })
            .map_err(|error| format!("Could not start the simulated microphone: {error}"))?;
        return Ok(SimMicrophone {
            stop,
            thread: Some(thread),
        });
    }
    let thread = std::thread::Builder::new()
        .name("sim-mic".to_owned())
        .spawn(move || {
        let mut consumed = simulator.events().len();
        let mut script_changes = simulator.script_changes();
        let mut mic = MicSynth::new(&simulator.scenario, &simulator.sounds());
        mic.seek(mic.sample_at_us(simulator.now_us()));
        let mut block = vec![0.0_f32; PERIOD];
        loop {
            // A new script origin moves the scripted shot sounds.
            if simulator.script_changes() != script_changes {
                script_changes = simulator.script_changes();
                let position = mic.position();
                consumed = simulator.events().len();
                mic = MicSynth::new(&simulator.scenario, &simulator.sounds());
                mic.seek(position);
            }
            let events = simulator.events();
            // An injected sound takes its seed from its ordinal in the
            // injected events, not from its onset (FR-SIM-003, A15).
            let file_events = simulator.file_events();
            for (index, event) in events.iter().enumerate().skip(consumed) {
                let sound = match index.checked_sub(file_events) {
                    Some(ordinal) => injected_sound(event, ordinal as u64),
                    None => event_sound(event),
                };
                if let Some(sound) = sound {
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
            // Record mode (FR-DATA-009, design D7): the audio does not run
            // ahead of the frames that the camera delivered.
            let first_us = libm::round(mic.us_at_sample(first)) as i64;
            while !simulator.audio_may_start(first_us) {
                if stopped.load(Ordering::Acquire) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            mic.fill(&mut block);
            if in_fault(&events, first_us, FaultDevice::MicrophoneLink) {
                simulator
                    .stats
                    .microphone_disconnects
                    .fetch_add(1, Ordering::Relaxed);
                lost("Microphone lost: the simulated microphone was disconnected (scenario fault)");
                return;
            }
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
    })
    .map_err(|error| format!("Could not start the simulated microphone: {error}"))?;
    Ok(SimMicrophone {
        stop,
        thread: Some(thread),
    })
}

/// The dataset audio of `replay` (FR-DATA-009): periods at the dataset
/// rate in real time, silence before the arm and after the end. When
/// `deliver` waits for a slow DSP worker, the next periods follow without
/// a pause until the audio is in time again.
fn play_dataset(
    simulator: &SimDevices,
    playback: &super::dataset::Playback,
    deliver: &mut impl FnMut(&[f32], Instant),
    stopped: impl Fn() -> bool,
) {
    let rate = f64::from(playback.rate.max(1));
    let origin_us = simulator.now_us();
    let mut block = vec![0.0_f32; PERIOD];
    for period in 0_u64.. {
        let first_us = origin_us as f64 + (period * PERIOD as u64) as f64 * 1e6 / rate;
        let end_us = first_us + PERIOD as f64 * 1e6 / rate;
        if !sleep_until(simulator.instant_at(libm::ceil(end_us) as i64), &stopped) {
            return;
        }
        match playback.base(simulator.now_us()) {
            Some(base) => {
                let delay_us = playback.take_audio_delay_us();
                if delay_us > 0 {
                    std::thread::sleep(std::time::Duration::from_micros(delay_us));
                }
                for (k, sample) in block.iter_mut().enumerate() {
                    *sample = playback.sample_at(base, first_us + k as f64 * 1e6 / rate);
                }
            }
            None => block.fill(0.0),
        }
        simulator
            .stats
            .audio_periods
            .fetch_add(1, Ordering::Relaxed);
        deliver(&block, simulator.instant_at(libm::round(first_us) as i64));
        playback.note_audio_until(libm::ceil(end_us) as i64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::time::Duration;

    const ACCURACY: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/scenarios/accuracy_ap10.json"
    );

    /// The duration of one period at the 48 kHz rate of the scenario, µs.
    const PERIOD_US: i64 = PERIOD as i64 * 1_000_000 / 48_000;

    /// Starts the microphone and collects the scenario time of the first
    /// sample of each period.
    fn collect(simulator: &Arc<SimDevices>) -> (SimMicrophone, Arc<Mutex<Vec<i64>>>) {
        let firsts = Arc::new(Mutex::new(Vec::new()));
        let (sink, clock) = (Arc::clone(&firsts), Arc::clone(simulator));
        let microphone = start(
            Arc::clone(simulator),
            move |_, first_at| {
                sink.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push(clock.scenario_us(first_at));
            },
            |_| {},
        )
        .expect("microphone");
        (microphone, firsts)
    }

    fn newest(firsts: &Mutex<Vec<i64>>) -> i64 {
        firsts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .copied()
            .max()
            .unwrap_or(i64::MIN)
    }

    /// Waits for `done`. A busy computer can make a period late, but it
    /// must not make it fail to come.
    fn wait_until(what: &str, done: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(Instant::now() < end, "{what} did not come in 20 s");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// FR-DATA-009 (design D7 of `lossless-record-simulator`): in record
    /// mode the microphone delivers no audio after the newest frame of the
    /// camera plus one period. Without a camera it runs in real time.
    #[test]
    fn fr_data_009_record_mode_microphone_follows_the_camera_clock() {
        let simulator = SimDevices::load_recording(&PathBuf::from(ACCURACY)).expect("devices");
        // The microphone runs before the first gate: a busy computer can
        // start its thread later than a gate that is only 50 ms ahead.
        let (microphone, firsts) = collect(&simulator);
        wait_until("the first period", || newest(&firsts) > i64::MIN);
        for ahead_us in [50_000, 100_000] {
            let gate = simulator.now_us() + ahead_us;
            simulator.note_camera_frame(gate);
            wait_until("the audio up to the gate", || {
                newest(&firsts) > gate - 2 * PERIOD_US
            });
            std::thread::sleep(Duration::from_millis(200));
            let reached = newest(&firsts);
            assert!(reached <= gate, "{reached} after {gate}");
        }

        // The camera closed: the microphone runs in real time again.
        simulator.clear_camera_clock();
        let gate = newest(&firsts);
        wait_until("audio after the last gate", || {
            newest(&firsts) > gate + 100_000
        });
        drop(microphone);
    }

    /// FR-CAP-011, A4: the microphone of a live session does not wait for
    /// the camera clock.
    #[test]
    fn fr_cap_011_live_microphone_does_not_wait_for_the_camera() {
        let scenario = oosst_core::simulator::scenario::Scenario::from_json(
            &std::fs::read_to_string(ACCURACY).expect("scenario file"),
        )
        .expect("scenario");
        let simulator = SimDevices::new(scenario, PathBuf::from(ACCURACY)).expect("devices");
        let gate = simulator.now_us() + 50_000;
        simulator.note_camera_frame(gate);
        let (microphone, firsts) = collect(&simulator);
        wait_until("audio after the gate", || newest(&firsts) > gate + 100_000);
        drop(microphone);
    }

    /// FR-DATA-009: the dataset microphone of `replay` does not wait for
    /// the camera clock.
    #[test]
    fn fr_data_009_replay_microphone_does_not_wait_for_the_camera() {
        let folder = crate::sim::tests::dataset_folder();
        let simulator = SimDevices::from_dataset(&folder).expect("devices");
        let _ = std::fs::remove_dir_all(&folder);
        let gate = simulator.now_us() + 50_000;
        simulator.note_camera_frame(gate);
        let (microphone, firsts) = collect(&simulator);
        wait_until("audio after the gate", || newest(&firsts) > gate + 100_000);
        drop(microphone);
    }
}
