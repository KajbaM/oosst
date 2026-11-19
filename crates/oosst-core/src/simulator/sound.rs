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
/// Seed offset of the injected sounds (FR-SIM-003, A15).
const INJECTED_SEED: u64 = 0x5EED_1A1E;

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
    /// Seed part of a random sound (neighbour shot, handling rustle). A
    /// scenario event uses its onset; an injected event uses its ordinal,
    /// so its samples do not depend on the request time (A15).
    #[serde(skip)]
    pub variant: u64,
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
            variant: u64::from(cycle.index),
        })
        .collect();
    sounds.extend(scenario.events.iter().filter_map(event_sound));
    sounds.sort_by_key(|sound| sound.onset_us);
    sounds
}

/// The sound of a scenario file event, if the event makes one. Its seed
/// part is its onset.
pub fn event_sound(event: &Event) -> Option<SoundEvent> {
    sound_with_variant(event, event.t_us() as u64)
}

/// The sound of the injected event with the 0-based `ordinal` in the
/// injected events (FR-SIM-003). Its seed part comes from the ordinal,
/// not from the onset, so the same injected sequence gives the same
/// samples at any request time (A15).
pub fn injected_sound(event: &Event, ordinal: u64) -> Option<SoundEvent> {
    sound_with_variant(event, INJECTED_SEED ^ ordinal)
}

fn sound_with_variant(event: &Event, variant: u64) -> Option<SoundEvent> {
    let (kind, db) = match event {
        Event::NeighbourShot { db, .. } => (SoundKind::Neighbour, *db),
        Event::HandlingNoise { db, .. } => (SoundKind::Handling, *db),
        _ => return None,
    };
    Some(SoundEvent {
        onset_us: event.t_us(),
        kind,
        db,
        variant,
    })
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
        let pcm = self.render(sound);
        let start = self.sample_at_us(sound.onset_us);
        let at = self.pending.partition_point(|(first, _)| *first <= start);
        self.pending.insert(at, (start, pcm));
    }

    /// The samples of `sound`, without the noise bed.
    pub fn render(&self, sound: SoundEvent) -> Vec<f32> {
        match sound.kind {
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
                self.seed ^ SOUND_SEED ^ sound.variant,
            ),
            SoundKind::Handling => {
                let mut pcm = thump(self.rate, sound.db);
                let rustling = rustle(self.rate, sound.db - 6.0, self.seed ^ sound.variant);
                crate::audio::synth::mix(&mut pcm, &rustling, 0);
                pcm
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    const BASIC: &str = include_str!("../../../../testdata/scenarios/basic_ap10.json");

    fn basic() -> Scenario {
        Scenario::from_json(BASIC).expect("scenario")
    }

    fn neighbour_at(t_s: f64) -> Event {
        Event::NeighbourShot { t_s, db: -26.0 }
    }

    fn handling_at(t_s: f64) -> Event {
        Event::HandlingNoise { t_s, db: -20.0 }
    }

    #[test]
    fn fr_sim_003_injected_sound_does_not_depend_on_the_injection_time() {
        let mic = MicSynth::new(&basic(), &[]);
        for (early, late) in [
            (neighbour_at(1.0), neighbour_at(1.734_567)),
            (handling_at(2.0), handling_at(9.000_013)),
        ] {
            let first = injected_sound(&early, 0).expect("sound");
            let second = injected_sound(&late, 0).expect("sound");
            assert_ne!(first.onset_us, second.onset_us);
            assert_eq!(mic.render(first), mic.render(second), "{early:?}");
            // Another ordinal gives another waveform.
            let other = injected_sound(&late, 1).expect("sound");
            assert_ne!(mic.render(first), mic.render(other), "{early:?}");
        }
        assert!(injected_sound(
            &Event::AudioDropout {
                t_s: 1.0,
                duration_s: 1.0
            },
            0
        )
        .is_none());
    }

    #[test]
    fn fr_sim_003_scenario_sound_keeps_its_onset_seed() {
        let scenario = basic();
        let mic = MicSynth::new(&scenario, &[]);
        let event = neighbour_at(35.2);
        let sound = event_sound(&event).expect("sound");
        let onset = event.t_us() as u64;
        // The waveform of a scenario neighbour shot before the change.
        let before = neighbour(
            scenario.audio.rate,
            scenario.audio.click_db,
            scenario.audio.click_db + 26.0,
            NEIGHBOUR_TILT_HZ,
            scenario.seed ^ SOUND_SEED ^ onset,
        );
        assert_eq!(mic.render(sound), before);
        let event = handling_at(12.5);
        let onset = event.t_us() as u64;
        let mut before = thump(scenario.audio.rate, -20.0);
        let rustling = rustle(scenario.audio.rate, -26.0, scenario.seed ^ onset);
        crate::audio::synth::mix(&mut before, &rustling, 0);
        assert_eq!(mic.render(event_sound(&event).expect("sound")), before);
    }
}
