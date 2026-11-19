//! Onset-detection DSP stages (FR-SHOT-001, docs/09 §3 steps 1–3):
//! 2nd-order Butterworth high-pass, peak-follower envelope and the adaptive
//! noise floor. All are allocation-free per sample and deterministic (A15:
//! coefficients use `libm`, processing is plain multiply-add).

/// Envelope release time constant τ (docs/09 §3 step 2).
pub const ENVELOPE_TAU_MS: f64 = 5.0;
/// Noise-floor frame length (docs/09 §3 step 3).
pub const NOISE_FRAME_MS: f64 = 10.0;
/// Noise-floor history: 2 s of frames.
pub const NOISE_FRAMES: usize = 200;
/// Frames after a candidate that are excluded from the noise floor.
pub const NOISE_EXCLUDE_MS: f64 = 300.0;
/// Noise-floor percentile.
pub const NOISE_PERCENTILE: f64 = 0.2;
/// dBFS reported for silence (and for an unknown noise floor).
pub const SILENCE_DB: f64 = -120.0;

/// Samples in `ms` at `rate`, rounded, at least 1.
pub fn ms_to_samples(ms: f64, rate: u32) -> u64 {
    (libm::round(ms * f64::from(rate) / 1000.0) as u64).max(1)
}

/// 20·log10(|x|), floored at [`SILENCE_DB`].
pub fn amplitude_db(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return SILENCE_DB;
    }
    (20.0 * libm::log10(x)).max(SILENCE_DB)
}

/// Linear amplitude of a dBFS level.
pub fn db_to_amplitude(db: f64) -> f64 {
    libm::pow(10.0, db / 20.0)
}

/// 2nd-order Butterworth high-pass (RBJ biquad, Q = 1/√2), transposed
/// direct form II in `f64`. A corner of 0 Hz bypasses the filter.
#[derive(Clone, Debug)]
pub struct HighPass {
    bypass: bool,
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl HighPass {
    pub fn new(corner_hz: f64, rate: u32) -> Result<Self, String> {
        if rate == 0 {
            return Err("Audio sample rate must be positive".into());
        }
        if !corner_hz.is_finite() || corner_hz < 0.0 {
            return Err("audio.hp_hz must be a finite, non-negative frequency".into());
        }
        if corner_hz >= 0.45 * f64::from(rate) {
            return Err(format!(
                "audio.hp_hz {corner_hz} Hz is too close to the Nyquist frequency of {rate} Hz"
            ));
        }
        if corner_hz == 0.0 {
            return Ok(Self {
                bypass: true,
                b0: 1.0,
                b1: 0.0,
                b2: 0.0,
                a1: 0.0,
                a2: 0.0,
                z1: 0.0,
                z2: 0.0,
            });
        }
        let w0 = 2.0 * core::f64::consts::PI * corner_hz / f64::from(rate);
        let cos = libm::cos(w0);
        let alpha = libm::sin(w0) / (2.0 * core::f64::consts::FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        Ok(Self {
            bypass: false,
            b0: (1.0 + cos) / 2.0 / a0,
            b1: -(1.0 + cos) / a0,
            b2: (1.0 + cos) / 2.0 / a0,
            a1: -2.0 * cos / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        })
    }

    pub fn process(&mut self, x: f64) -> f64 {
        if self.bypass {
            return x;
        }
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

/// Peak follower `e[n] = max(|y[n]|, e[n−1]·exp(−1/(τ·fs)))`.
#[derive(Clone, Debug)]
pub struct Envelope {
    decay: f64,
    value: f64,
}

impl Envelope {
    pub fn new(rate: u32) -> Self {
        let tau_samples = ENVELOPE_TAU_MS / 1000.0 * f64::from(rate.max(1));
        Self {
            decay: libm::exp(-1.0 / tau_samples),
            value: 0.0,
        }
    }

    pub fn process(&mut self, y: f64) -> f64 {
        self.value = y.abs().max(self.value * self.decay);
        self.value
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn reset(&mut self) {
        self.value = 0.0;
    }
}

/// Adaptive noise floor: the 20th percentile of the mean envelope of 10 ms
/// frames over the last 2 s, excluding frames within 300 ms after any
/// candidate (docs/09 §3 step 3). Fixed memory; the percentile is computed
/// once per frame.
#[derive(Clone, Debug)]
pub struct NoiseFloor {
    frame_len: u64,
    exclude_len: u64,
    frame_pos: u64,
    frame_start: u64,
    frame_sum: f64,
    /// Frames starting at or before this index are excluded.
    exclude_until: Option<u64>,
    frames: [f64; NOISE_FRAMES],
    count: usize,
    next: usize,
    scratch: [f64; NOISE_FRAMES],
    floor_db: Option<f64>,
    excluded_frames: u64,
}

impl NoiseFloor {
    pub fn new(rate: u32) -> Self {
        Self {
            frame_len: ms_to_samples(NOISE_FRAME_MS, rate),
            exclude_len: ms_to_samples(NOISE_EXCLUDE_MS, rate),
            frame_pos: 0,
            frame_start: 0,
            frame_sum: 0.0,
            exclude_until: None,
            frames: [0.0; NOISE_FRAMES],
            count: 0,
            next: 0,
            scratch: [0.0; NOISE_FRAMES],
            floor_db: None,
            excluded_frames: 0,
        }
    }

    /// Adds the envelope value of sample `index`. Returns `true` when a
    /// frame completed and the floor was updated.
    pub fn process(&mut self, envelope: f64, index: u64) -> bool {
        if self.frame_pos == 0 {
            self.frame_start = index;
        }
        self.frame_sum += envelope;
        self.frame_pos += 1;
        if self.frame_pos < self.frame_len {
            return false;
        }
        let mean = self.frame_sum / self.frame_len as f64;
        let excluded = self
            .exclude_until
            .is_some_and(|until| self.frame_start <= until);
        self.frame_pos = 0;
        self.frame_sum = 0.0;
        if excluded {
            self.excluded_frames += 1;
            return false;
        }
        self.frames[self.next] = mean;
        self.next = (self.next + 1) % NOISE_FRAMES;
        self.count = (self.count + 1).min(NOISE_FRAMES);
        let values = &mut self.scratch[..self.count];
        values.copy_from_slice(&self.frames[..self.count]);
        // Nearest-rank percentile.
        let rank = libm::ceil(NOISE_PERCENTILE * self.count as f64) as usize;
        let k = rank.clamp(1, self.count) - 1;
        let (_, value, _) = values.select_nth_unstable_by(k, f64::total_cmp);
        self.floor_db = Some(amplitude_db(*value));
        true
    }

    /// Excludes the frame containing `trigger_index` and the frames that
    /// start within 300 ms after it.
    pub fn exclude_after(&mut self, trigger_index: u64) {
        self.exclude_until = Some(trigger_index.saturating_add(self.exclude_len));
    }

    /// The floor in dBFS; `None` until the first frame.
    pub fn floor_db(&self) -> Option<f64> {
        self.floor_db
    }

    /// Frames skipped because they followed a candidate.
    pub fn excluded_frames(&self) -> u64 {
        self.excluded_frames
    }

    pub fn reset(&mut self) {
        let excluded = self.excluded_frames;
        *self = Self {
            excluded_frames: excluded,
            ..self.clone_empty()
        };
    }

    fn clone_empty(&self) -> Self {
        Self {
            frame_len: self.frame_len,
            exclude_len: self.exclude_len,
            frame_pos: 0,
            frame_start: 0,
            frame_sum: 0.0,
            exclude_until: None,
            frames: [0.0; NOISE_FRAMES],
            count: 0,
            next: 0,
            scratch: [0.0; NOISE_FRAMES],
            floor_db: None,
            excluded_frames: 0,
        }
    }
}

/// `audio.env.v1` record rate, Hz (docs/16 §5.3).
pub const ENVELOPE_STREAM_HZ: u64 = 500;

/// Reduces the per-sample envelope to `audio.env.v1` records (FR-DATA-003,
/// docs/16 §5.3). Bin k holds the samples with `index · 500 / rate = k`.
/// A record holds the largest envelope value of its bin, linear full scale
/// × 65535, rounded and limited to 65535.
#[derive(Clone, Debug)]
pub struct EnvelopeDecimator {
    rate: u64,
    bin: Option<u64>,
    peak: f64,
}

impl EnvelopeDecimator {
    pub fn new(rate: u32) -> Self {
        Self {
            rate: u64::from(rate.max(1)),
            bin: None,
            peak: 0.0,
        }
    }

    /// The first sample index of bin `bin`.
    pub fn first_index(&self, bin: u64) -> u64 {
        (bin.saturating_mul(self.rate)).div_ceil(ENVELOPE_STREAM_HZ)
    }

    /// Adds the envelope value of sample `index`. When the sample starts a
    /// new bin, returns the first sample index and the record of the
    /// previous bin. A bin with no samples (a gap) gives no record.
    pub fn push(
        &mut self,
        index: u64,
        envelope: f64,
    ) -> Option<(u64, crate::stream::AudioEnvRecord)> {
        let value = if envelope.is_finite() { envelope } else { 0.0 };
        let bin = index.saturating_mul(ENVELOPE_STREAM_HZ) / self.rate;
        match self.bin {
            Some(current) if current == bin => {
                self.peak = self.peak.max(value);
                None
            }
            previous => {
                let peak = core::mem::replace(&mut self.peak, value);
                self.bin = Some(bin);
                let level = libm::round(peak.clamp(0.0, 1.0) * 65535.0) as u16;
                previous.map(|current| {
                    (
                        self.first_index(current),
                        crate::stream::AudioEnvRecord { level },
                    )
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RMS gain for a sine after the filter has settled.
    fn sine_gain(filter: &mut HighPass, hz: f64, rate: u32) -> f64 {
        let (mut sum_x, mut sum_y) = (0.0, 0.0);
        for n in 0..rate {
            let x = libm::sin(2.0 * core::f64::consts::PI * hz * f64::from(n) / f64::from(rate));
            let y = filter.process(x);
            if n >= rate / 2 {
                sum_x += x * x;
                sum_y += y * y;
            }
        }
        libm::sqrt(sum_y / sum_x)
    }

    #[test]
    fn fr_shot_001_high_pass_is_a_second_order_butterworth() {
        for rate in [44_100, 48_000] {
            let gain = |hz| sine_gain(&mut HighPass::new(1000.0, rate).expect("filter"), hz, rate);
            // −3 dB at the corner, −12 dB/octave below, flat above.
            assert!((amplitude_db(gain(1000.0)) + 3.01).abs() < 0.05);
            assert!((amplitude_db(gain(250.0)) + 24.1).abs() < 0.3);
            assert!(amplitude_db(gain(200.0)) < -27.0);
            assert!(amplitude_db(gain(8000.0)).abs() < 0.05);
        }
        let mut bypass = HighPass::new(0.0, 48_000).expect("bypass");
        assert_eq!(bypass.process(0.25), 0.25);
        assert!(HighPass::new(30_000.0, 48_000).is_err());
        assert!(HighPass::new(f64::NAN, 48_000).is_err());
        assert!(HighPass::new(100.0, 0).is_err());
    }

    #[test]
    fn fr_shot_001_envelope_attacks_instantly_and_decays_with_tau() {
        let mut envelope = Envelope::new(48_000);
        assert_eq!(envelope.process(-0.5), 0.5);
        // After τ = 5 ms (240 samples) the envelope is 1/e of the peak.
        let mut value = 0.0;
        for _ in 0..240 {
            value = envelope.process(0.0);
        }
        assert!((value / 0.5 - libm::exp(-1.0)).abs() < 1e-9);
        envelope.reset();
        assert_eq!(envelope.value(), 0.0);
    }

    #[test]
    fn fr_shot_001_noise_floor_is_the_20th_percentile_excluding_candidates() {
        let rate = 48_000;
        let mut floor = NoiseFloor::new(rate);
        assert_eq!(floor.floor_db(), None);
        // 2 s of frames: 80 % at 0.01 (−40 dB), 20 % louder.
        let mut index = 0_u64;
        for frame in 0..200 {
            let level = if frame % 5 == 0 { 0.1 } else { 0.01 };
            for _ in 0..480 {
                floor.process(level, index);
                index += 1;
            }
        }
        assert!((floor.floor_db().expect("floor") + 40.0).abs() < 1e-9);
        // A candidate: the next 300 ms of loud frames are excluded.
        floor.exclude_after(index);
        for _ in 0..(480 * 30) {
            floor.process(0.5, index);
            index += 1;
        }
        assert!((floor.floor_db().expect("floor") + 40.0).abs() < 1e-9);
        assert_eq!(floor.excluded_frames(), 30);
        // Later frames count again: a sustained louder bed raises the floor.
        for _ in 0..(480 * 200) {
            floor.process(0.02, index);
            index += 1;
        }
        assert!((floor.floor_db().expect("floor") - amplitude_db(0.02)).abs() < 1e-9);
        assert_eq!(floor.excluded_frames(), 31);
        floor.reset();
        assert_eq!(floor.floor_db(), None);
        assert_eq!(floor.excluded_frames(), 31);
    }

    #[test]
    fn fr_shot_001_level_conversions() {
        assert_eq!(amplitude_db(0.0), SILENCE_DB);
        assert!((amplitude_db(0.1) + 20.0).abs() < 1e-12);
        assert!((db_to_amplitude(-20.0) - 0.1).abs() < 1e-12);
        assert_eq!(ms_to_samples(10.0, 44_100), 441);
        assert_eq!(ms_to_samples(0.0, 48_000), 1);
    }

    #[test]
    fn fr_data_003_envelope_decimator_gives_500_hz_bin_maxima() {
        let mut decimator = EnvelopeDecimator::new(48_000);
        let mut records = Vec::new();
        for index in 0..48_000_u64 {
            let envelope = if index == 100 { 0.5 } else { 0.001 };
            records.extend(decimator.push(index, envelope));
        }
        // 500 bins of 96 samples; the last bin is still open.
        assert_eq!(records.len(), 499);
        assert_eq!(
            records[1],
            (96, crate::stream::AudioEnvRecord { level: 32768 })
        );
        assert_eq!(records[2].1.level, 66);
        // 44.1 kHz bins have 88 or 89 samples.
        let decimator = EnvelopeDecimator::new(44_100);
        assert_eq!(
            (decimator.first_index(1), decimator.first_index(5)),
            (89, 441)
        );
        // A gap closes the open bin; values above full scale are limited.
        let mut decimator = EnvelopeDecimator::new(48_000);
        assert_eq!(decimator.push(0, 2.0), None);
        let closed = decimator.push(960, 0.0).expect("record");
        assert_eq!(closed, (0, crate::stream::AudioEnvRecord { level: 65535 }));
    }
}
