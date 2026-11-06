//! Deterministic synthetic audio (docs/19 §2.4, §4.3) for tests and the
//! simulator microphone: shot clicks (0.5 ms impulse + band-limited noise
//! burst, τ = 8 ms), dry-fire clicks, handling thumps and rustle,
//! neighbour shots (attenuated, darker) and a pink-noise bed. Randomness is
//! a seeded ChaCha8 stream (A15).

use super::dsp::{db_to_amplitude, ms_to_samples, HighPass};
use rand_chacha::ChaCha8Rng;
use rand_core::{RngCore, SeedableRng};

fn uniform(rng: &mut ChaCha8Rng) -> f64 {
    f64::from(rng.next_u32()) / f64::from(u32::MAX) * 2.0 - 1.0
}

fn normalise_peak(signal: &mut [f32], peak_db: f64) {
    let peak = signal.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    if peak > 0.0 {
        let gain = (db_to_amplitude(peak_db) / f64::from(peak)) as f32;
        for value in signal.iter_mut() {
            *value *= gain;
        }
    }
}

/// One-pole low-pass in place (spectral tilt).
fn low_pass(signal: &mut [f32], corner_hz: f64, rate: u32) {
    let a = libm::exp(-2.0 * core::f64::consts::PI * corner_hz / f64::from(rate));
    let mut state = 0.0_f64;
    for value in signal.iter_mut() {
        state = (1.0 - a) * f64::from(*value) + a * state;
        *value = state as f32;
    }
}

/// Live shot or air-gun click: a 0.5 ms impulse plus a band-limited
/// (≈ 1.5–8 kHz) noise burst decaying with τ = 8 ms; 80 ms long, peak at
/// `peak_db` dBFS.
pub fn shot(rate: u32, peak_db: f64, seed: u64) -> Vec<f32> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let len = ms_to_samples(80.0, rate) as usize;
    let impulse = ms_to_samples(0.5, rate) as usize;
    let tau = 8.0e-3 * f64::from(rate);
    let mut hp = HighPass::new(1500.0_f64.min(0.2 * f64::from(rate)), rate).ok();
    let mut signal: Vec<f32> = (0..len)
        .map(|n| {
            let burst = 0.6 * uniform(&mut rng) * libm::exp(-(n as f64) / tau);
            let click = if n < impulse { 1.0 } else { 0.0 };
            let x = click + burst;
            hp.as_mut().map_or(x, |filter| filter.process(x)) as f32
        })
        .collect();
    low_pass(&mut signal, 8000.0, rate);
    normalise_peak(&mut signal, peak_db);
    signal
}

/// Dry-fire click: a 3 kHz tone burst with a linear `rise_ms` attack and a
/// τ = 2 ms decay (AT-SHOT-01), peak `peak_db` dBFS, 40 ms long.
pub fn click(rate: u32, peak_db: f64, rise_ms: f64) -> Vec<f32> {
    let len = ms_to_samples(40.0, rate) as usize;
    let rise = (rise_ms * f64::from(rate) / 1000.0).max(1.0);
    let tau = 2.0e-3 * f64::from(rate);
    let mut signal: Vec<f32> = (0..len)
        .map(|n| {
            let n = n as f64;
            let envelope = if n < rise {
                n / rise
            } else {
                libm::exp(-(n - rise) / tau)
            };
            let carrier = libm::sin(2.0 * core::f64::consts::PI * 3000.0 * n / f64::from(rate));
            (envelope * carrier) as f32
        })
        .collect();
    normalise_peak(&mut signal, peak_db);
    signal
}

/// Handling thump: 200 Hz with an 8 ms raised-cosine attack and a 40 ms
/// decay (AT-SHOT-02), 150 ms long.
pub fn thump(rate: u32, peak_db: f64) -> Vec<f32> {
    let len = ms_to_samples(150.0, rate) as usize;
    let attack = 8.0e-3 * f64::from(rate);
    let tau = 40.0e-3 * f64::from(rate);
    let mut signal: Vec<f32> = (0..len)
        .map(|n| {
            let n = n as f64;
            let envelope = if n < attack {
                0.5 - 0.5 * libm::cos(core::f64::consts::PI * n / attack)
            } else {
                libm::exp(-(n - attack) / tau)
            };
            let carrier = libm::sin(2.0 * core::f64::consts::PI * 200.0 * n / f64::from(rate));
            (envelope * carrier) as f32
        })
        .collect();
    normalise_peak(&mut signal, peak_db);
    signal
}

/// Handling rustle: broadband noise with a slow 30 ms attack, 200 ms long.
pub fn rustle(rate: u32, peak_db: f64, seed: u64) -> Vec<f32> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let len = ms_to_samples(200.0, rate) as usize;
    let attack = 30.0e-3 * f64::from(rate);
    let mut signal: Vec<f32> = (0..len)
        .map(|n| {
            let n = n as f64;
            let envelope = (n / attack).min(1.0) * libm::exp(-n / (80.0e-3 * f64::from(rate)));
            (envelope * uniform(&mut rng)) as f32
        })
        .collect();
    normalise_peak(&mut signal, peak_db);
    signal
}

/// A neighbour's shot as heard on this lane: the same kind of sound,
/// attenuated by `attenuation_db` and darker (one-pole low-pass at
/// `tilt_hz`).
pub fn neighbour(
    rate: u32,
    own_peak_db: f64,
    attenuation_db: f64,
    tilt_hz: f64,
    seed: u64,
) -> Vec<f32> {
    let mut signal = shot(rate, 0.0, seed);
    low_pass(&mut signal, tilt_hz, rate);
    normalise_peak(&mut signal, own_peak_db - attenuation_db);
    signal
}

/// Streaming pink-noise source (Paul Kellet's filter on seeded uniform
/// white noise). The simulator microphone uses it block by block.
#[derive(Clone, Debug)]
pub struct PinkNoise {
    rng: ChaCha8Rng,
    b: [f64; 7],
}

impl PinkNoise {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: ChaCha8Rng::seed_from_u64(seed),
            b: [0.0; 7],
        }
    }

    /// The next unscaled sample.
    pub fn next_sample(&mut self) -> f64 {
        let b = &mut self.b;
        let white = uniform(&mut self.rng);
        b[0] = 0.99886 * b[0] + white * 0.0555179;
        b[1] = 0.99332 * b[1] + white * 0.0750759;
        b[2] = 0.96900 * b[2] + white * 0.1538520;
        b[3] = 0.86650 * b[3] + white * 0.3104856;
        b[4] = 0.55000 * b[4] + white * 0.5329522;
        b[5] = -0.7616 * b[5] - white * 0.0168980;
        let pink = b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + white * 0.5362;
        b[6] = white * 0.115926;
        pink
    }
}

/// RMS of a signal.
pub fn rms(signal: &[f32]) -> f64 {
    libm::sqrt(
        signal
            .iter()
            .map(|v| f64::from(*v) * f64::from(*v))
            .sum::<f64>()
            / signal.len().max(1) as f64,
    )
}

/// Pink-noise bed (Paul Kellet's filter) with RMS `rms_db` dBFS.
pub fn pink_noise(rate: u32, seconds: f64, rms_db: f64, seed: u64) -> Vec<f32> {
    let mut source = PinkNoise::new(seed);
    let len = libm::round(seconds * f64::from(rate)) as usize;
    let mut signal: Vec<f32> = (0..len).map(|_| source.next_sample() as f32).collect();
    let rms = rms(&signal);
    if rms > 0.0 {
        let gain = (db_to_amplitude(rms_db) / rms) as f32;
        for value in signal.iter_mut() {
            *value *= gain;
        }
    }
    signal
}

/// Adds `sound` into `into` starting at sample `at` (truncated at the end).
pub fn mix(into: &mut [f32], sound: &[f32], at: usize) {
    for (slot, value) in into.iter_mut().skip(at).zip(sound) {
        *slot += value;
    }
}

/// Hard-clips to ±1 (an overloaded input).
pub fn clip(signal: &mut [f32]) {
    for value in signal.iter_mut() {
        *value = value.clamp(-1.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::dsp::amplitude_db;

    fn peak_db(signal: &[f32]) -> f64 {
        amplitude_db(f64::from(
            signal.iter().fold(0.0_f32, |m, v| m.max(v.abs())),
        ))
    }

    #[test]
    fn fr_shot_001_synthetic_sounds_are_deterministic_and_levelled() {
        assert_eq!(shot(48_000, -12.0, 3), shot(48_000, -12.0, 3));
        assert_ne!(shot(48_000, -12.0, 3), shot(48_000, -12.0, 4));
        assert!((peak_db(&shot(44_100, -12.0, 1)) + 12.0).abs() < 1e-3);
        assert!((peak_db(&click(48_000, -10.0, 1.0)) + 10.0).abs() < 1e-3);
        assert!((peak_db(&thump(48_000, -10.0)) + 10.0).abs() < 1e-3);
        assert!((peak_db(&rustle(48_000, -30.0, 2)) + 30.0).abs() < 1e-3);
        assert!((peak_db(&neighbour(48_000, -12.0, 15.0, 2000.0, 5)) + 27.0).abs() < 1e-3);
        let bed = pink_noise(48_000, 1.0, -60.0, 9);
        let rms =
            libm::sqrt(bed.iter().map(|v| f64::from(*v * *v)).sum::<f64>() / bed.len() as f64);
        assert!((amplitude_db(rms) + 60.0).abs() < 0.01);
        let mut signal = vec![0.0; 10];
        mix(&mut signal, &[2.0, -3.0, 0.5], 8);
        clip(&mut signal);
        assert_eq!(&signal[7..], &[0.0, 1.0, -1.0]);
    }
}
