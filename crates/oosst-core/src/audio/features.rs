//! Candidate features (FR-SHOT-003, docs/09 §4), computed over the window
//! [n0 − 5 ms, n0 + 60 ms] of the high-passed signal y and its envelope e.

use super::dsp::{amplitude_db, db_to_amplitude, ms_to_samples, SILENCE_DB};
use super::fft::Fft;
use serde::{Deserialize, Serialize};

/// Feature window before the onset.
pub const FEATURE_PRE_MS: f64 = 5.0;
/// Feature window after the onset; also the `decay_ms` cap.
pub const FEATURE_POST_MS: f64 = 60.0;
/// Band edges of `bands_db` in Hz (docs/09 §4).
pub const BANDS_HZ: [(f64, f64); 5] = [
    (500.0, 1000.0),
    (1000.0, 2000.0),
    (2000.0, 4000.0),
    (4000.0, 8000.0),
    (8000.0, 16000.0),
];

/// The rise starts and ends at these fractions of the envelope peak.
const RISE_START: f64 = 0.1;
const RISE_END: f64 = 0.9;
/// The rise starts at least at this factor above the noise floor (6 dB):
/// the envelope of a constant noise stays below it.
const RISE_NOISE_FACTOR: f64 = 2.0;
/// The largest start fraction of the rise.
const RISE_START_MAX: f64 = 0.5;

/// The start of the rise as a fraction of the envelope peak, for the noise
/// floor as a fraction of the peak. 10 % of a quiet click can be below the
/// noise, and the rise then started at the begin of the window.
fn rise_start(noise: f64) -> f64 {
    (noise * RISE_NOISE_FACTOR).clamp(RISE_START, RISE_START_MAX)
}

/// Features of one sound candidate (docs/09 §4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Features {
    /// 20·log10(max |y|) over the window, dBFS.
    pub peak_db: f64,
    /// Envelope rise from 10 % to 90 % of its peak, ms. In noise it starts
    /// above the noise ([`rise_start`]).
    pub rise_ms: f64,
    /// Envelope fall from its peak to 20 dB below, ms (capped at 60).
    pub decay_ms: f64,
    /// Peak / RMS over the window.
    pub crest: f64,
    /// Band energy relative to the total, dB; `None` above Nyquist.
    pub bands_db: [Option<f64>; 5],
    /// Power-weighted spectral centroid, Hz.
    pub centroid_hz: f64,
    /// Zero crossings per ms.
    pub zcr: f64,
    /// `peak_db − nf_db`.
    pub snr_db: f64,
}

/// Reusable buffers for [`Features`] at one sample rate.
#[derive(Clone, Debug)]
pub struct FeatureExtractor {
    rate: u32,
    pre: usize,
    len: usize,
    fft: Fft,
    hann: Vec<f64>,
    power: Vec<f64>,
}

impl FeatureExtractor {
    pub fn new(rate: u32) -> Result<Self, String> {
        if rate == 0 {
            return Err("Audio sample rate must be positive".into());
        }
        let pre = ms_to_samples(FEATURE_PRE_MS, rate) as usize;
        let len = pre + ms_to_samples(FEATURE_POST_MS, rate) as usize;
        let fft = Fft::new(len.next_power_of_two())?;
        let hann = (0..len)
            .map(|n| {
                0.5 - 0.5 * libm::cos(2.0 * core::f64::consts::PI * n as f64 / (len - 1) as f64)
            })
            .collect();
        let power = vec![0.0; fft.size() / 2 + 1];
        Ok(Self {
            rate,
            pre,
            len,
            fft,
            hann,
            power,
        })
    }

    /// Samples of the window before the onset.
    pub fn pre_samples(&self) -> usize {
        self.pre
    }

    /// Window length in samples.
    pub fn window_len(&self) -> usize {
        self.len
    }

    /// Features of the window `y`, `e` (each [`Self::window_len`] samples,
    /// starting 5 ms before the onset). `noise_floor_db` is `None` before
    /// the floor is known; the SNR then uses [`SILENCE_DB`].
    pub fn compute(&mut self, y: &[f64], e: &[f64], noise_floor_db: Option<f64>) -> Features {
        let len = y.len().min(e.len()).min(self.len);
        let (y, e) = (&y[..len], &e[..len]);
        let ms_per_sample = 1000.0 / f64::from(self.rate);
        let peak = y.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
        let peak_db = amplitude_db(peak);
        let sum_sq: f64 = y.iter().map(|v| v * v).sum();
        let rms = if len == 0 {
            0.0
        } else {
            libm::sqrt(sum_sq / len as f64)
        };
        let crest = if rms > 0.0 { peak / rms } else { 0.0 };

        // Envelope rise and decay.
        let (env_peak_index, env_peak) = e.iter().enumerate().fold(
            (0, 0.0_f64),
            |(bi, bv), (i, &v)| if v > bv { (i, v) } else { (bi, bv) },
        );
        let (rise_ms, decay_ms) = if env_peak > 0.0 {
            let noise = noise_floor_db.map_or(0.0, db_to_amplitude);
            let start = rise_start(noise / env_peak);
            let t10 = e.iter().position(|&v| v >= start * env_peak).unwrap_or(0);
            let t90 = e[t10..]
                .iter()
                .position(|&v| v >= RISE_END * env_peak)
                .map_or(env_peak_index, |offset| t10 + offset);
            // The part of the 10 % to 90 % rise that the time covers.
            let part = (RISE_END - start) / (RISE_END - RISE_START);
            let decay_end = e[env_peak_index..]
                .iter()
                .position(|&v| v < 0.1 * env_peak)
                .unwrap_or(len - env_peak_index);
            (
                (t90 - t10) as f64 * ms_per_sample / part,
                (decay_end as f64 * ms_per_sample).min(FEATURE_POST_MS),
            )
        } else {
            (0.0, 0.0)
        };

        // Zero crossings (0 counts as positive).
        let crossings = y
            .windows(2)
            .filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0))
            .count();
        let zcr = if len > 1 {
            crossings as f64 / (len as f64 * ms_per_sample)
        } else {
            0.0
        };

        // Hann-windowed power spectrum.
        let hann = &self.hann;
        self.fft
            .power_spectrum(y.iter().zip(hann).map(|(v, w)| v * w), &mut self.power);
        let bin_hz = f64::from(self.rate) / self.fft.size() as f64;
        let nyquist = f64::from(self.rate) / 2.0;
        let (mut total, mut weighted) = (0.0, 0.0);
        let mut bands = [0.0_f64; 5];
        for (k, &p) in self.power.iter().enumerate().skip(1) {
            let f = k as f64 * bin_hz;
            total += p;
            weighted += f * p;
            for (band, &(lo, hi)) in bands.iter_mut().zip(&BANDS_HZ) {
                if f >= lo && f < hi {
                    *band += p;
                }
            }
        }
        let mut bands_db = [None; 5];
        for ((out, energy), &(_, hi)) in bands_db.iter_mut().zip(bands).zip(&BANDS_HZ) {
            if hi <= nyquist {
                *out = Some(if total > 0.0 && energy > 0.0 {
                    (10.0 * libm::log10(energy / total)).max(SILENCE_DB)
                } else {
                    SILENCE_DB
                });
            }
        }
        Features {
            peak_db,
            rise_ms,
            decay_ms,
            crest,
            bands_db,
            centroid_hz: if total > 0.0 { weighted / total } else { 0.0 },
            zcr,
            snr_db: peak_db - noise_floor_db.unwrap_or(SILENCE_DB),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::dsp::Envelope;

    fn features_of(signal: &[f64], rate: u32, nf: Option<f64>) -> Features {
        let mut extractor = FeatureExtractor::new(rate).expect("extractor");
        let mut envelope = Envelope::new(rate);
        let e: Vec<f64> = signal.iter().map(|&v| envelope.process(v)).collect();
        extractor.compute(signal, &e, nf)
    }

    #[test]
    fn fr_shot_003_features_of_a_tone_burst() {
        let rate = 48_000;
        let extractor = FeatureExtractor::new(rate).expect("extractor");
        assert_eq!(extractor.pre_samples(), 240);
        assert_eq!(extractor.window_len(), 3120);
        // 3 kHz tone, 0.5 amplitude, starting at the onset, 1 ms linear
        // attack, then flat until the window end.
        let signal: Vec<f64> = (0..3120)
            .map(|n| {
                if n < 240 {
                    return 0.0;
                }
                let k = (n - 240) as f64;
                let attack = (k / 48.0).min(1.0);
                0.5 * attack * libm::sin(2.0 * core::f64::consts::PI * 3000.0 * k / 48_000.0)
            })
            .collect();
        let features = features_of(&signal, rate, Some(-60.0));
        assert!((features.peak_db - amplitude_db(0.5)).abs() < 0.01);
        assert!((features.snr_db - (features.peak_db + 60.0)).abs() < 1e-12);
        assert!(
            features.rise_ms > 0.5 && features.rise_ms < 1.2,
            "{features:?}"
        );
        // No decay inside the window: capped by the window end.
        assert!(
            features.decay_ms > 58.0 && features.decay_ms <= 60.0,
            "{features:?}"
        );
        assert!(
            (features.centroid_hz - 3000.0).abs() < 200.0,
            "{features:?}"
        );
        // 6 crossings per ms for 3 kHz over the 60 ms that carry the tone.
        assert!(
            (features.zcr - 6.0 * 60.0 / 65.0).abs() < 0.2,
            "{features:?}"
        );
        // Nearly all energy in the 2–4 kHz band.
        assert!(features.bands_db[2].expect("band") > -0.5, "{features:?}");
        assert!(features.bands_db[0].expect("band") < -30.0, "{features:?}");
        assert!(features.crest > 1.3 && features.crest < 1.6, "{features:?}");
    }

    #[test]
    fn fr_shot_003_impulse_decays_and_low_rates_omit_high_bands() {
        let rate = 16_000;
        let extractor = FeatureExtractor::new(rate).expect("extractor");
        let len = extractor.window_len();
        let mut signal = vec![0.0; len];
        signal[extractor.pre_samples()] = 0.8;
        let features = features_of(&signal, rate, None);
        assert_eq!(features.rise_ms, 0.0);
        // −20 dB after τ·ln(10) = 11.5 ms.
        assert!((features.decay_ms - 11.5).abs() < 0.2, "{features:?}");
        assert!((features.snr_db - (features.peak_db - SILENCE_DB)).abs() < 1e-12);
        // Nyquist 8 kHz: the 8–16 kHz band is omitted.
        assert!(features.bands_db[3].is_some());
        assert!(features.bands_db[4].is_none());
        let silent = features_of(&vec![0.0; len], rate, None);
        assert_eq!(silent.peak_db, SILENCE_DB);
        assert_eq!(silent.crest, 0.0);
        assert_eq!(silent.bands_db[0], Some(SILENCE_DB));
        assert!(FeatureExtractor::new(0).is_err());
    }
}
