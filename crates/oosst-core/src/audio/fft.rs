//! Minimal deterministic radix-2 FFT for candidate band features
//! (docs/09 §4). Twiddles come from `libm` (A15); buffers are allocated once.

/// In-place complex FFT of a fixed power-of-two size.
#[derive(Clone, Debug)]
pub struct Fft {
    size: usize,
    cos: Vec<f64>,
    sin: Vec<f64>,
    re: Vec<f64>,
    im: Vec<f64>,
}

impl Fft {
    pub fn new(size: usize) -> Result<Self, String> {
        if size < 2 || !size.is_power_of_two() {
            return Err("FFT size must be a power of two ≥ 2".into());
        }
        let half = size / 2;
        let angle = |k: usize| -2.0 * core::f64::consts::PI * k as f64 / size as f64;
        Ok(Self {
            size,
            cos: (0..half).map(|k| libm::cos(angle(k))).collect(),
            sin: (0..half).map(|k| libm::sin(angle(k))).collect(),
            re: vec![0.0; size],
            im: vec![0.0; size],
        })
    }

    pub fn size(&self) -> usize {
        self.size
    }

    /// Power |X[k]|² of bins `0..=size/2` of the real signal `input`
    /// (zero-padded or truncated to `size`), written to `power`.
    pub fn power_spectrum(&mut self, input: impl Iterator<Item = f64>, power: &mut [f64]) {
        self.re.fill(0.0);
        self.im.fill(0.0);
        for (slot, x) in self.re.iter_mut().zip(input) {
            *slot = x;
        }
        self.transform();
        for (k, out) in power.iter_mut().enumerate().take(self.size / 2 + 1) {
            *out = self.re[k] * self.re[k] + self.im[k] * self.im[k];
        }
    }

    fn transform(&mut self) {
        let n = self.size;
        let bits = n.trailing_zeros();
        for i in 0..n {
            let j = i.reverse_bits() >> (usize::BITS - bits);
            if j > i {
                self.re.swap(i, j);
                self.im.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= n {
            let step = n / len;
            for start in (0..n).step_by(len) {
                for k in 0..len / 2 {
                    let (wr, wi) = (self.cos[k * step], self.sin[k * step]);
                    let (a, b) = (start + k, start + k + len / 2);
                    let tr = self.re[b] * wr - self.im[b] * wi;
                    let ti = self.re[b] * wi + self.im[b] * wr;
                    self.re[b] = self.re[a] - tr;
                    self.im[b] = self.im[a] - ti;
                    self.re[a] += tr;
                    self.im[a] += ti;
                }
            }
            len *= 2;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_shot_003_fft_matches_a_direct_dft() {
        let size = 64;
        let mut fft = Fft::new(size).expect("fft");
        assert_eq!(fft.size(), size);
        let signal: Vec<f64> = (0..50)
            .map(|n| libm::sin(n as f64 * 0.7) + 0.3 * libm::cos(n as f64 * 2.1))
            .collect();
        let mut power = vec![0.0; size / 2 + 1];
        fft.power_spectrum(signal.iter().copied(), &mut power);
        for (k, value) in power.iter().enumerate() {
            let (mut re, mut im) = (0.0, 0.0);
            for (n, x) in signal.iter().enumerate() {
                let angle = -2.0 * core::f64::consts::PI * (k * n) as f64 / size as f64;
                re += x * libm::cos(angle);
                im += x * libm::sin(angle);
            }
            assert!((value - (re * re + im * im)).abs() < 1e-9, "bin {k}");
        }
        assert!(Fft::new(48).is_err());
        assert!(Fft::new(1).is_err());
    }
}
