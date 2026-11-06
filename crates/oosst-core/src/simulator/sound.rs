//! Audio synthesis of the simulator microphone (FR-SIM-001, docs/19 §4.3).
//!
//! [`MicSynth`] produces the PCM stream block by block: a pink-noise bed
//! plus the sounds of the scenario (own shots, neighbour shots, handling
//! noise). The sounds come from `audio::synth`. The sample clock can run
//! fast or slow against the scenario (host) clock by `audio.drift_ppm`.
//!
//! The own-shot sound starts at the true onset `t_shot − av_offset`
//! (docs/09 §6.1), at the nearest sample.

use super::scenario::{Event, Scenario, SimFireMode};
use super::trajectory::Trajectory;
use crate::audio::dsp::db_to_amplitude;
use crate::audio::synth::{click, neighbour, rms, rustle, shot, thump, PinkNoise};
use serde::Serialize;

/// Rise time of the dry-fire click, ms.
const CLICK_RISE_MS: f64 = 0.1;
/// Spectral tilt of a neighbour shot, Hz.
const NEIGHBOUR_TILT_HZ: f64 = 2000.0;
/// Seed offsets of the sound streams (A15).
const NOISE_SEED: u64 = 0x5EED_0A0D;
const SOUND_SEED: u64 = 0x5EED_50D0;

/// The kind of a scheduled sound.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SoundKind {
    /// The shooter's own shot `index` (0-based).
    OwnShot {
        index: u32,
    },
    Neighbour,
    Handling,
}

/// One sound on the scenario clock.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct SoundEvent {
    /// Onset, µs of scenario time.
    pub onset_us: i64,
    #[serde(flatten)]
    pub kind: SoundKind,
    /// Peak level, dBFS.
    pub db: f64,
}

/// The own-shot sounds of a trajectory plus the sound events of a list.
pub fn scheduled_sounds(scenario: &Scenario, trajectory: &Trajectory) -> Vec<SoundEvent> {
    let offset_us = libm::round(scenario.audio.av_offset_ms * 1000.0) as i64;
    let mut sounds: Vec<SoundEvent> = trajectory
        .cycles()
        .iter()
        .map(|cycle| SoundEvent {
            onset_us: cycle.shot_us - offset_us,
            kind: SoundKind::OwnShot { index: cycle.index },
            db: scenario.audio.click_db,
        })
        .collect();
    sounds.extend(scenario.events.iter().filter_map(event_sound));
    sounds.sort_by_key(|sound| sound.onset_us);
    sounds
}

/// The sound of an event, if the event makes one.
pub fn event_sound(event: &Event) -> Option<SoundEvent> {
    match event {
        Event::NeighbourShot { db, .. } => Some(SoundEvent {
            onset_us: event.t_us(),
            kind: SoundKind::Neighbour,
            db: *db,
        }),
        Event::HandlingNoise { db, .. } => Some(SoundEvent {
            onset_us: event.t_us(),
            kind: SoundKind::Handling,
            db: *db,
        }),
        _ => None,
    }
}

/// Streaming PCM source of the simulated microphone.
#[derive(Clone, Debug)]
pub struct MicSynth {
    rate: u32,
    /// Samples per µs of scenario time (with the drift).
    samples_per_us: f64,
    fire_mode: SimFireMode,
    click_db: f64,
    seed: u64,
    noise: PinkNoise,
    noise_gain: f64,
    /// Rendered sounds not yet fully played: (first sample, PCM), sorted.
    pending: Vec<(u64, Vec<f32>)>,
    next: u64,
}

impl MicSynth {
    pub fn new(scenario: &Scenario, sounds: &[SoundEvent]) -> Self {
        let audio = &scenario.audio;
        let mut calibration = PinkNoise::new(scenario.seed ^ NOISE_SEED);
        let probe: Vec<f32> = (0..audio.rate)
            .map(|_| calibration.next_sample() as f32)
            .collect();
        let raw_rms = rms(&probe);
        let noise_gain = if raw_rms > 0.0 {
            db_to_amplitude(audio.noise_db) / raw_rms
        } else {
            0.0
        };
        let mut synth = Self {
            rate: audio.rate,
            samples_per_us: f64::from(audio.rate) * (1.0 + audio.drift_ppm * 1e-6) / 1e6,
            fire_mode: scenario.shots.fire_mode,
            click_db: audio.click_db,
            seed: scenario.seed,
            noise: PinkNoise::new(scenario.seed ^ NOISE_SEED),
            noise_gain,
            pending: Vec::new(),
            next: 0,
        };
        for sound in sounds {
            synth.add(*sound);
        }
        synth
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Index of the next sample that [`Self::fill`] produces.
    pub fn position(&self) -> u64 {
        self.next
    }

    /// The sample index of scenario time `t_us` (nearest sample).
    pub fn sample_at_us(&self, t_us: i64) -> u64 {
        libm::round(t_us.max(0) as f64 * self.samples_per_us) as u64
    }

    /// Scenario time of sample `index`, µs.
    pub fn us_at_sample(&self, index: u64) -> f64 {
        index as f64 / self.samples_per_us
    }

    /// Schedules a sound. A sound that starts before the current position
    /// plays only its remaining part.
    pub fn add(&mut self, sound: SoundEvent) {
        let pcm = match sound.kind {
            SoundKind::OwnShot { index } => match self.fire_mode {
                SimFireMode::Dry => click(self.rate, sound.db, CLICK_RISE_MS),
                SimFireMode::Air | SimFireMode::Cartridge => shot(
                    self.rate,
                    sound.db,
                    self.seed ^ SOUND_SEED ^ u64::from(index),
                ),
            },
            SoundKind::Neighbour => neighbour(
                self.rate,
                self.click_db,
                self.click_db - sound.db,
                NEIGHBOUR_TILT_HZ,
                self.seed ^ SOUND_SEED ^ (sound.onset_us as u64),
            ),
            SoundKind::Handling => {
                let mut pcm = thump(self.rate, sound.db);
                let rustling = rustle(
                    self.rate,
                    sound.db - 6.0,
                    self.seed ^ (sound.onset_us as u64),
                );
                crate::audio::synth::mix(&mut pcm, &rustling, 0);
                pcm
            }
        };
        let start = self.sample_at_us(sound.onset_us);
        let at = self.pending.partition_point(|(first, _)| *first <= start);
        self.pending.insert(at, (start, pcm));
    }

    /// Moves the stream forward to sample `index` without output. The
    /// noise stays the same as if every sample was produced.
    pub fn seek(&mut self, index: u64) {
        while self.next < index {
            self.noise.next_sample();
            self.next += 1;
        }
        let next = self.next;
        self.pending
            .retain(|(start, pcm)| start + pcm.len() as u64 > next);
    }

    /// Fills `out` with the next samples of the stream.
    pub fn fill(&mut self, out: &mut [f32]) {
        let first = self.next;
        let end = first + out.len() as u64;
        for value in out.iter_mut() {
            *value = (self.noise.next_sample() * self.noise_gain) as f32;
        }
        for (start, pcm) in &self.pending {
            if *start >= end {
                break;
            }
            let sound_end = start + pcm.len() as u64;
            if sound_end <= first {
                continue;
            }
            let from = first.max(*start);
            for index in from..end.min(sound_end) {
                out[(index - first) as usize] += pcm[(index - start) as usize];
            }
        }
        self.pending
            .retain(|(start, pcm)| start + pcm.len() as u64 > end);
        self.next = end;
    }
}
