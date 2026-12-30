//! The taught sounds of a gun (FR-SHOT-005, docs/09 §5.1).

use super::AudioService;
use oosst_core::audio::{
    classify_candidate, fingerprint::Fingerprint, Features, FireKind, Label, TaughtFingerprints,
};
use oosst_core::settings::Settings;
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};

/// A teach run trains from its last samples (FR-SHOT-005, docs/09 §5.1).
pub(super) const TEACH_SAMPLES: usize = oosst_core::audio::fingerprint::MAX_TRAINING_SHOTS;

/// The samples that "Save" of a teach run needs.
pub(super) const TEACH_MIN_SAMPLES: usize = oosst_core::audio::fingerprint::MIN_TRAINING_SHOTS;

/// A teach run (FR-SHOT-005): the candidates that pass G2 and G3 are the
/// samples of one fire kind, also outside a session.
pub(super) struct TeachRun {
    pub(super) fire_kind: FireKind,
    /// The newest samples, oldest first.
    pub(super) samples: VecDeque<Features>,
    /// The onset of the last sample: a sample needs `audio.refractory_ms`
    /// after it, as G3 does after an accepted shot.
    pub(super) last_onset_us: Option<i64>,
}

impl AudioService {
    /// The live or dry label of a candidate with the fingerprints of the
    /// current equipment profile (FR-SHOT-015, core `classify_candidate`).
    pub fn label(&self, settings: &Settings, features: &Features) -> Label {
        let prints = self
            .fingerprints
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let taught = TaughtFingerprints {
            dry: prints.get(&FireKind::Dry),
            live: prints.get(&FireKind::Live),
        };
        classify_candidate(settings, features, taught)
    }

    pub fn fingerprint(&self, kind: FireKind) -> Option<Fingerprint> {
        self.fingerprints
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&kind)
            .cloned()
    }

    /// `teach` of `GET /api/v1/audio`: the fire kind, the samples and the
    /// samples that "Save" needs, or `null` without a teach run.
    pub(super) fn teach_status(&self) -> Value {
        self.teach
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .map_or(Value::Null, |run| {
                json!({
                    "fire_kind": run.fire_kind,
                    "samples": run.samples.len(),
                    "needed": TEACH_MIN_SAMPLES,
                })
            })
    }

    /// Starts a teach run of `kind` (FR-SHOT-005). Refused while another
    /// run is active or when the capture does not run.
    pub fn start_teach(&self, kind: FireKind) -> Result<Value, String> {
        if !self.is_running() {
            return Err("Audio capture is not running".to_owned());
        }
        {
            let mut teach = self
                .teach
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(run) = teach.as_ref() {
                return Err(format!(
                    "A teach run of the fire kind {} is active",
                    run.fire_kind.as_str()
                ));
            }
            *teach = Some(TeachRun {
                fire_kind: kind,
                samples: VecDeque::new(),
                last_onset_us: None,
            });
        }
        tracing::info!(fire_kind = kind.as_str(), "teach run started");
        Ok(self.teach_status())
    }

    /// Offers a candidate that passed G2 and G3 to the teach run. Returns
    /// true when the run keeps it as a sample.
    pub fn offer_teach_sample(
        &self,
        onset_us: i64,
        features: Features,
        refractory_us: i64,
    ) -> bool {
        let mut teach = self
            .teach
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(run) = teach.as_mut() else {
            return false;
        };
        if run
            .last_onset_us
            .is_some_and(|last| onset_us - last < refractory_us)
        {
            return false;
        }
        run.last_onset_us = Some(onset_us);
        run.samples.push_back(features);
        while run.samples.len() > TEACH_SAMPLES {
            run.samples.pop_front();
        }
        true
    }

    /// "Save" of the teach run (FR-SHOT-005): trains the fingerprint of its
    /// fire kind from the last 5 to 10 samples and ends the run. With too
    /// few samples the run stays active and nothing is stored.
    pub fn finish_teach(&self) -> Result<(FireKind, Fingerprint), String> {
        let mut teach = self
            .teach
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let run = teach
            .as_ref()
            .ok_or_else(|| "No teach run is active".to_owned())?;
        if run.samples.len() < TEACH_MIN_SAMPLES {
            return Err(format!(
                "{} of {TEACH_MIN_SAMPLES} shots",
                run.samples.len()
            ));
        }
        let samples: Vec<Features> = run.samples.iter().copied().collect();
        let print = Fingerprint::train(&samples, false)?;
        let kind = run.fire_kind;
        *teach = None;
        drop(teach);
        self.fingerprints
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(kind, print.clone());
        tracing::info!(
            fire_kind = kind.as_str(),
            samples = print.shots,
            "fingerprint taught"
        );
        Ok((kind, print))
    }

    /// Cancels the teach run. Returns false without a run.
    pub fn cancel_teach(&self) -> bool {
        let run = self
            .teach
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(run) = &run {
            tracing::info!(
                fire_kind = run.fire_kind.as_str(),
                samples = run.samples.len(),
                "teach run cancelled"
            );
        }
        run.is_some()
    }

    pub fn delete_fingerprint(&self, kind: FireKind) -> bool {
        self.fingerprints
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&kind)
            .is_some()
    }

    /// The shot fingerprints by fire kind, and the kept keys (`retired`).
    /// They belong to the current equipment profile (docs/16
    /// `fingerprints_json`, FR-SHOT-005).
    pub fn fingerprints_json(&self) -> Value {
        let mut all = self
            .fingerprints_kept
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        for (kind, print) in self
            .fingerprints
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
        {
            all.insert(kind.as_str().to_owned(), json!(print));
        }
        Value::Object(all)
    }

    /// Installs the stored fingerprints of the current equipment profile in
    /// place of all others. A key that is not a fire kind (`retired`) is
    /// kept for the next save and not used. Invalid stored data gives no
    /// fingerprint for that key and an error: the label and G6 never use
    /// the fingerprints of another profile.
    pub fn load_fingerprints(&self, value: &Value) -> Result<(), String> {
        let mut prints = BTreeMap::new();
        let mut kept = serde_json::Map::new();
        let mut errors = Vec::new();
        match value {
            Value::Null => {}
            Value::Object(map) => {
                for (key, print) in map {
                    let Some(kind) = FireKind::ALL.into_iter().find(|kind| kind.as_str() == key)
                    else {
                        kept.insert(key.clone(), print.clone());
                        continue;
                    };
                    match serde_json::from_value::<Fingerprint>(print.clone()) {
                        Ok(print) => {
                            prints.insert(kind, print);
                        }
                        Err(error) => errors.push(format!("{key}: {error}")),
                    }
                }
            }
            other => errors.push(format!("not an object: {other}")),
        }
        *self
            .fingerprints
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = prints;
        *self
            .fingerprints_kept
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = kept;
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }
}
