//! Shot fingerprint, "Learn my shot" (FR-SHOT-005, docs/09 §5.1).
//!
//! Template: per-feature mean μ and standard deviation σ of 5–10 accepted
//! shots over `peak_db` (optional), `rise_ms`, `decay_ms`, `crest`, the
//! `bands_db` present in every training shot and `centroid_hz`. σ floor:
//! max(σ, 1 dB) for dB features, max(σ, 0.1·|μ|) for the others, and at
//! least [`TIME_SIGMA_FLOOR_MS`] for `rise_ms` and `decay_ms` (Q-SHOT-4:
//! an impulsive shot's rise is ≈ 0 ms at sample resolution, so 0.1·|μ|
//! alone would turn one sample of jitter into a huge z-score).
//! Similarity = exp(−0.5 · mean_i(((f_i − μ_i)/σ_i)²)) ∈ (0, 1].

use super::features::Features;
use serde::{Deserialize, Serialize};

/// Training needs at least this many shots (docs/09 §5.1).
pub const MIN_TRAINING_SHOTS: usize = 5;
/// The wizard uses at most this many shots.
pub const MAX_TRAINING_SHOTS: usize = 10;
/// σ floor of the time features (Q-SHOT-4).
pub const TIME_SIGMA_FLOOR_MS: f64 = 0.5;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Db,
    TimeMs,
    Other,
}

/// One template term.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FingerprintTerm {
    /// Feature name, for example `bands_db[2]`.
    pub feature: String,
    pub mean: f64,
    /// σ after the floor.
    pub sigma: f64,
}

/// A trained shot template.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fingerprint {
    pub shots: usize,
    pub uses_peak: bool,
    pub terms: Vec<FingerprintTerm>,
}

/// Feature values in template order; `None` where a band is missing.
fn values(features: &Features, uses_peak: bool) -> Vec<(String, Option<f64>, Kind)> {
    let mut out = Vec::with_capacity(10);
    if uses_peak {
        out.push(("peak_db".to_owned(), Some(features.peak_db), Kind::Db));
    }
    out.push(("rise_ms".to_owned(), Some(features.rise_ms), Kind::TimeMs));
    out.push(("decay_ms".to_owned(), Some(features.decay_ms), Kind::TimeMs));
    out.push(("crest".to_owned(), Some(features.crest), Kind::Other));
    for (index, band) in features.bands_db.iter().enumerate() {
        out.push((format!("bands_db[{index}]"), *band, Kind::Db));
    }
    out.push((
        "centroid_hz".to_owned(),
        Some(features.centroid_hz),
        Kind::Other,
    ));
    out
}

impl Fingerprint {
    /// Trains a template from the features of 5–10 accepted shots.
    pub fn train(shots: &[Features], uses_peak: bool) -> Result<Self, String> {
        if !(MIN_TRAINING_SHOTS..=MAX_TRAINING_SHOTS).contains(&shots.len()) {
            return Err(format!(
                "Fingerprint training needs {MIN_TRAINING_SHOTS}–{MAX_TRAINING_SHOTS} shots, got {}",
                shots.len()
            ));
        }
        let rows: Vec<_> = shots.iter().map(|f| values(f, uses_peak)).collect();
        let mut terms = Vec::new();
        for (column, (name, _, kind)) in rows[0].iter().enumerate() {
            let column_values: Option<Vec<f64>> = rows.iter().map(|row| row[column].1).collect();
            // A band missing in any shot (above Nyquist) is left out.
            let Some(column_values) = column_values else {
                continue;
            };
            if column_values.iter().any(|v| !v.is_finite()) {
                return Err(format!("Feature {name} is not finite"));
            }
            let n = column_values.len() as f64;
            let mean = column_values.iter().sum::<f64>() / n;
            let variance = column_values
                .iter()
                .map(|v| (v - mean) * (v - mean))
                .sum::<f64>()
                / (n - 1.0);
            let floor = match kind {
                Kind::Db => 1.0,
                Kind::TimeMs => (0.1 * mean.abs()).max(TIME_SIGMA_FLOOR_MS),
                Kind::Other => 0.1 * mean.abs(),
            };
            // μ = 0 without spread (for example rise 0 ms in every shot):
            // a tiny σ keeps the term usable without dividing by zero.
            let sigma = libm::sqrt(variance).max(floor).max(1e-3);
            terms.push(FingerprintTerm {
                feature: name.clone(),
                mean,
                sigma,
            });
        }
        Ok(Self {
            shots: shots.len(),
            uses_peak,
            terms,
        })
    }

    /// Similarity of `features` to the template, in (0, 1].
    pub fn similarity(&self, features: &Features) -> f64 {
        let row = values(features, self.uses_peak);
        let (mut sum, mut count) = (0.0, 0.0);
        for term in &self.terms {
            let Some(value) = row
                .iter()
                .find(|(name, _, _)| *name == term.feature)
                .and_then(|(_, value, _)| *value)
            else {
                continue;
            };
            let z = (value - term.mean) / term.sigma;
            sum += z * z;
            count += 1.0;
        }
        if count == 0.0 {
            return 0.0;
        }
        libm::exp(-0.5 * sum / count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(variation: f64) -> Features {
        Features {
            peak_db: -10.0 + variation,
            rise_ms: 0.4 + 0.05 * variation,
            decay_ms: 12.0 + variation,
            crest: 6.0 + 0.2 * variation,
            bands_db: [
                Some(-25.0 + variation),
                Some(-12.0),
                Some(-3.0 - 0.5 * variation),
                Some(-7.0),
                None,
            ],
            centroid_hz: 3500.0 + 100.0 * variation,
            zcr: 6.0,
            snr_db: 50.0,
        }
    }

    #[test]
    fn fr_shot_005_fingerprint_trains_and_scores_similarity() {
        let training: Vec<_> = [-1.0, -0.5, 0.0, 0.5, 1.0]
            .iter()
            .map(|&v| shot(v))
            .collect();
        let print = Fingerprint::train(&training, false).expect("trained");
        assert_eq!(print.shots, 5);
        // rise, decay, crest, four bands, centroid; the missing band and
        // peak_db are left out.
        assert_eq!(print.terms.len(), 8);
        assert!(print.terms.iter().all(|t| t.feature != "peak_db"));
        assert!(print.terms.iter().all(|t| t.feature != "bands_db[4]"));
        // σ floor: the constant band gets 1 dB, crest gets 0.1·|μ| = 0.6.
        let band1 = print
            .terms
            .iter()
            .find(|t| t.feature == "bands_db[1]")
            .expect("band");
        assert_eq!(band1.sigma, 1.0);
        let crest = print
            .terms
            .iter()
            .find(|t| t.feature == "crest")
            .expect("crest");
        assert!((crest.sigma - 0.6).abs() < 1e-12);
        // rise (μ 0.4 ms, σ 0.04 ms) gets the 0.5 ms time floor.
        let rise = print
            .terms
            .iter()
            .find(|t| t.feature == "rise_ms")
            .expect("rise");
        assert_eq!(rise.sigma, TIME_SIGMA_FLOOR_MS);
        // The template mean scores 1; own-like shots score high; a
        // different sound (low centroid, slow) scores low.
        assert!((print.similarity(&shot(0.0)) - 1.0).abs() < 1e-12);
        assert!(print.similarity(&shot(0.5)) > 0.6);
        let mut other = shot(0.0);
        other.centroid_hz = 900.0;
        other.rise_ms = 4.0;
        other.decay_ms = 50.0;
        other.bands_db = [Some(-3.0), Some(-8.0), Some(-20.0), Some(-30.0), None];
        assert!(print.similarity(&other) < 0.01);
        // Peak use is optional.
        let with_peak = Fingerprint::train(&training, true).expect("trained");
        assert_eq!(with_peak.terms.len(), 9);
        let mut quiet = shot(0.0);
        quiet.peak_db = -40.0;
        assert!(with_peak.similarity(&quiet) < print.similarity(&quiet));
    }

    #[test]
    fn fr_shot_005_fingerprint_needs_5_to_10_finite_shots() {
        assert!(Fingerprint::train(&vec![shot(0.0); 4], false).is_err());
        assert!(Fingerprint::train(&vec![shot(0.0); 11], false).is_err());
        let mut bad = vec![shot(0.0); 5];
        bad[2].crest = f64::NAN;
        assert!(Fingerprint::train(&bad, false).is_err());
        // Identical shots with a zero-valued feature still train.
        let mut flat = shot(0.0);
        flat.rise_ms = 0.0;
        let print = Fingerprint::train(&vec![flat; 5], false).expect("flat");
        assert!((print.similarity(&flat) - 1.0).abs() < 1e-12);
        let empty = Fingerprint {
            shots: 5,
            uses_peak: false,
            terms: Vec::new(),
        };
        assert_eq!(empty.similarity(&flat), 0.0);
    }
}
