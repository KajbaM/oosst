//! The target faces of the session: the face in use, the faces of the
//! earlier shots and the targets of the plan (FR-MOD-008, docs/12 §3.4).

use super::view::{SessionFace, ShotView};
use super::Actor;
use oosst_core::session::SessionState;
use std::sync::Arc;

impl Actor {
    /// Target swap between phases (docs/12 §3.4): later shots score on the
    /// new face; each shot keeps its own `target_id`.
    pub(super) fn switch_target(&mut self, target_id: String) {
        match load_target(&target_id) {
            Ok(target) => {
                self.trace_gate.configure_target(&target);
                let projectile_mm =
                    oosst_core::targets::effective_projectile_mm(&target, self.projectile_sources);
                if self.snapshot.faces.is_empty() {
                    self.record_face(&self.snapshot.target_id.clone());
                }
                self.snapshot.projectile_mm = Some(projectile_mm);
                self.set_face(target.with_projectile(Some(projectile_mm)));
                self.record_face(&target_id);
                self.snapshot.target_id = target_id;
            }
            Err(error) => tracing::warn!(%target_id, %error, "target swap without target data"),
        }
    }

    /// Makes `target`, with the effective projectile, the current face, and
    /// keeps it for the later corrections of its shots.
    pub(super) fn set_face(&mut self, target: oosst_core::Target) {
        let target = Arc::new(target);
        self.faces.insert(target.id.clone(), Arc::clone(&target));
        self.target = Some(target);
    }

    /// Adds the face `target_id` to the snapshot, one time. The History
    /// jobs score each shot on its own face (docs/16 §6).
    pub(super) fn record_face(&mut self, target_id: &str) {
        if self.snapshot.faces.iter().any(|f| f.target_id == target_id) {
            return;
        }
        let Some(face) = self.faces.get(target_id) else {
            return;
        };
        let document = crate::target_data(target_id)
            .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok());
        if let Some(target) = document {
            self.snapshot.faces.push(SessionFace {
                target_id: target_id.to_owned(),
                projectile_mm: face.default_projectile_diameter_mm,
                target,
            });
        }
    }

    /// The face of `shot`: after a target swap, an earlier shot keeps the
    /// face that it was shot on (docs/12 §3.4).
    pub(super) fn face_of(&self, shot: &ShotView) -> Option<&Arc<oosst_core::Target>> {
        self.faces.get(&shot.target_id).or(self.target.as_ref())
    }
}

/// The targets of all phases of the plan. A missing target is an error
/// before the session starts (FR-MOD-008): at the target change it is too
/// late, the shots would score on the face of the phase before.
pub(super) fn plan_targets(engine: &SessionState) -> Result<Vec<String>, String> {
    let mut targets: Vec<String> = Vec::new();
    for step in &engine.plan {
        let oosst_core::session::PlanStep::Phase { target_id, .. } = step else {
            continue;
        };
        if targets.contains(target_id) {
            continue;
        }
        load_target(target_id).map_err(|error| {
            format!("The preset uses the target \"{target_id}\", which the station cannot load: {error}")
        })?;
        targets.push(target_id.clone());
    }
    Ok(targets)
}

pub(super) fn load_target(target_id: &str) -> Result<oosst_core::Target, String> {
    let json = crate::target_data(target_id).ok_or_else(|| "Unknown target id".to_owned())?;
    serde_json::from_str(&json).map_err(|error| error.to_string())
}
