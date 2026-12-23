//! The metrics patch off the hot path (NFR-REL-002, FR-SHOT-006, OpenSpec
//! change `shot-work-flat` design D2).
//!
//! Each valid shot moves the centres (`metrics.ten_a_center`) and with
//! them the values `p10a0`, `p10a5` and `da_mm` of earlier shots. The work
//! of the patch grows with the shot count. The actor therefore does two
//! things:
//!
//! 1. It keeps the inputs of the last patch of each shot and sends only the
//!    shots whose centres or other inputs changed (step 1).
//! 2. It sends an immutable input to the blocking pool, and applies the
//!    result only when the shot list did not change since the input
//!    (`shots_revision`), else it asks for a new patch (step 2, A5).

use super::Actor;
use oosst_core::analysis::AnalysisShot;
use oosst_core::metrics::{center_metrics, shot_centers, MetricParams, ShotCenters};
use oosst_core::trace::KeptSamples;
use oosst_core::Target;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The values of the patch (docs/11 §2.2, §2.3): only these read the centres.
const PATCH_KEYS: [&str; 3] = ["p10a0", "p10a5", "da_mm"];

/// The inputs of the patch of one shot, bit for bit. A shot with the same
/// key as at its last applied patch gets the same values (step 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PatchKey {
    t_us: i64,
    position_bits: [u64; 2],
    score: (u8, u16, bool),
    previous_us: Option<i64>,
    center_bits: [u64; 4],
}

impl PatchKey {
    fn new(shot: &AnalysisShot, t_us: i64, previous_us: Option<i64>, centers: ShotCenters) -> Self {
        Self {
            t_us,
            position_bits: [shot.x_mm.to_bits(), shot.y_mm.to_bits()],
            score: (shot.score_int, shot.score_tenths, shot.inner_ten),
            previous_us,
            center_bits: [
                centers.ten_a.0.to_bits(),
                centers.ten_a.1.to_bits(),
                centers.mpi.0.to_bits(),
                centers.mpi.1.to_bits(),
            ],
        }
    }
}

/// One shot of a patch input.
struct PatchShot {
    id: u32,
    t_us: i64,
    shot: AnalysisShot,
    previous_us: Option<i64>,
    centers: ShotCenters,
    key: PatchKey,
    /// The face that the shot was shot on.
    target: Arc<Target>,
    points: Arc<KeptSamples>,
}

/// The immutable input of a patch. The blocking pool computes it
/// (`PatchInput::compute`); the actor does not wait for it.
pub(crate) struct PatchInput {
    session_id: Option<String>,
    revision: u64,
    params: MetricParams,
    shots: Vec<PatchShot>,
}

/// The new values of one shot.
struct PatchValues {
    id: u32,
    key: PatchKey,
    values: [Option<Value>; 3],
}

/// The result of a patch, for `Actor::finish_patch`.
pub(crate) struct PatchResult {
    session_id: Option<String>,
    revision: u64,
    shots: Vec<PatchValues>,
}

impl PatchInput {
    /// The ids of the shots in the input.
    #[cfg(test)]
    pub(crate) fn ids(&self) -> Vec<u32> {
        self.shots.iter().map(|shot| shot.id).collect()
    }

    /// Runs the centre analyzers of each shot of the input (core, A2).
    pub(crate) fn compute(self) -> PatchResult {
        let shots = self
            .shots
            .iter()
            .filter_map(|shot| {
                // The compact samples give the same values (D7).
                let fresh = center_metrics(
                    &shot.points.trace_points(),
                    &shot.target,
                    &shot.shot,
                    shot.t_us,
                    shot.previous_us,
                    shot.centers,
                    &self.params,
                );
                let fresh = serde_json::to_value(fresh).ok()?;
                Some(PatchValues {
                    id: shot.id,
                    key: shot.key,
                    values: PATCH_KEYS.map(|key| fresh.get(key).cloned()),
                })
            })
            .collect();
        PatchResult {
            session_id: self.session_id,
            revision: self.revision,
            shots,
        }
    }
}

impl Actor {
    /// Asks for a metrics patch. The actor loop starts it after the
    /// current command (`start_patch`).
    pub(crate) fn want_metrics_patch(&mut self) {
        self.patch_wanted = true;
    }

    /// Forgets the patch inputs of the shot `id`: its kept samples changed.
    pub(crate) fn forget_patch_key(&mut self, id: u32) {
        self.patch_keys.remove(&id);
    }

    /// The input of the asked patch: only the shots whose inputs changed
    /// since their last applied patch (step 1). `None` when no patch is
    /// asked for or no shot changed.
    pub(crate) fn start_patch(&mut self) -> Option<PatchInput> {
        if !std::mem::take(&mut self.patch_wanted) {
            return None;
        }
        let params = self.metric_params();
        let shots = &self.snapshot.shots;
        let centers = shot_centers(&super::view::center_shots(shots), params.ten_a_center);
        let mut counted: Vec<i64> = shots
            .iter()
            .filter(|shot| shot.counts_in_results())
            .map(|shot| shot.t_us)
            .collect();
        counted.sort_unstable();
        let mut input = Vec::new();
        for (index, view) in shots.iter().enumerate() {
            let Some(points) = self.shot_points.get(&view.id) else {
                continue;
            };
            let Some(target) = self.face_of(view).cloned() else {
                continue;
            };
            // The latest counted shot before this shot (`previous_shot_us`).
            let before = counted.partition_point(|t_us| *t_us < view.t_us);
            let previous_us = before.checked_sub(1).map(|last| counted[last]);
            let shot = AnalysisShot {
                x_mm: view.x_mm,
                y_mm: view.y_mm,
                score_int: view.score_int,
                score_tenths: view.score_tenths,
                inner_ten: view.inner_ten,
                counted_int: None,
                counted_tenths: None,
            };
            // Only the centre parts that the analyzers read (core rule).
            let read = centers[index].read_by(&params);
            let key = PatchKey::new(&shot, view.t_us, previous_us, read);
            if self.patch_keys.get(&view.id) == Some(&key) {
                continue;
            }
            input.push(PatchShot {
                id: view.id,
                t_us: view.t_us,
                shot,
                previous_us,
                centers: centers[index],
                key,
                target,
                points: Arc::clone(points),
            });
        }
        (!input.is_empty()).then(|| PatchInput {
            session_id: self.snapshot.session_id.clone(),
            revision: self.snapshot.shots_revision,
            params,
            shots: input,
        })
    }

    /// Applies `result`: the changed values go to the shots and to the
    /// clients in one `shot.metrics_patch` (docs/17 §3.6). A result of an
    /// older shot list asks for a new patch.
    pub(crate) fn finish_patch(&mut self, result: PatchResult) {
        if result.session_id != self.snapshot.session_id {
            return;
        }
        if result.revision != self.snapshot.shots_revision {
            self.want_metrics_patch();
            return;
        }
        let index_of: BTreeMap<u32, usize> = self
            .snapshot
            .shots
            .iter()
            .enumerate()
            .map(|(index, shot)| (shot.id, index))
            .collect();
        let mut patch: BTreeMap<&'static str, Map<String, Value>> = BTreeMap::new();
        for shot in result.shots {
            let Some(&index) = index_of.get(&shot.id) else {
                continue;
            };
            self.patch_keys.insert(shot.id, shot.key);
            let view = Arc::make_mut(&mut self.snapshot.shots[index]);
            let current = view.metrics.get_or_insert_with(|| json!({}));
            for (key, value) in PATCH_KEYS.into_iter().zip(shot.values) {
                if current.get(key) != value.as_ref() {
                    let value = value.unwrap_or(Value::Null);
                    current[key] = value.clone();
                    patch
                        .entry(key)
                        .or_default()
                        .insert(shot.id.to_string(), value);
                }
            }
        }
        if patch.is_empty() {
            return;
        }
        let t_us = self.clock_us;
        let data = json!({ "metrics": patch });
        self.emit_shot("shot.metrics_patch", t_us, |_, shots_revision| {
            let mut data = data;
            data["shots_revision"] = json!(shots_revision);
            data
        });
        // Derived values (A9): the next periodic write stores them, within
        // `storage.stream_flush_ms`. An immediate full write for each shot
        // is not necessary (docs/16 §5).
        self.patch_unsaved = true;
    }

    /// A patch that did not finish (a panic in the blocking pool): counted
    /// and logged (A10). The shots keep their values until the next patch.
    pub(crate) fn fail_patch(&mut self, error: &str) {
        self.metrics_job_failures += 1;
        tracing::warn!(%error, "metrics patch failed");
    }

    /// Runs the asked patch at once. Tests and the load test use it in
    /// place of the blocking pool.
    #[cfg(test)]
    pub(crate) fn run_patch_now(&mut self) {
        if let Some(input) = self.start_patch() {
            let result = input.compute();
            self.finish_patch(result);
        }
    }
}
