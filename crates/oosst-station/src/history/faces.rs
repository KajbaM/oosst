//! The target faces of a stored session (docs/12 §3.4, docs/16 §6).
//!
//! `session.target_json` is the face at the start of the session. After a
//! target swap, `snapshot.faces` has each face with its document and its
//! effective projectile diameter. A session stored before that field
//! existed gets the later faces from the target library.

use super::error;
use crate::{ShotView, Snapshot};
use oosst_core::Target;
use rusqlite::{Connection, OptionalExtension};

/// The effective projectile diameter on the face `first`, the one at the
/// start of the session. `snapshot.projectile_mm` is the one of the last
/// face.
pub(super) fn first_projectile(first: &str, snapshot: &Snapshot) -> Option<f64> {
    snapshot
        .faces
        .iter()
        .find(|face| face.target_id == first)
        .map_or(snapshot.projectile_mm, |face| Some(face.projectile_mm))
}

pub(super) struct Faces {
    first: Target,
    later: Vec<Target>,
}

impl Faces {
    /// The faces of the session with the stored `target_json`, each one
    /// with its effective projectile diameter (FR-SCO-006).
    pub(super) fn load(target_json: &str, snapshot: &Snapshot) -> Result<Self, String> {
        let first: Target = serde_json::from_str(target_json).map_err(error)?;
        let projectile = first_projectile(&first.id, snapshot);
        let mut faces = Self {
            first: first.with_projectile(projectile),
            later: Vec::new(),
        };
        for face in &snapshot.faces {
            if faces.of_id(&face.target_id).is_none() {
                let target: Target = serde_json::from_value(face.target.clone()).map_err(error)?;
                faces
                    .later
                    .push(target.with_projectile(Some(face.projectile_mm)));
            }
        }
        for shot in &snapshot.shots {
            if faces.of(shot).is_some() {
                continue;
            }
            if let Some(json) = crate::target_data(&shot.target_id) {
                let target: Target = serde_json::from_str(&json).map_err(error)?;
                faces
                    .later
                    .push(target.with_projectile(snapshot.projectile_mm));
            }
        }
        Ok(faces)
    }

    /// The face at the start of the session.
    pub(super) fn first(&self) -> &Target {
        &self.first
    }

    fn of_id(&self, target_id: &str) -> Option<&Target> {
        std::iter::once(&self.first)
            .chain(&self.later)
            .find(|face| face.id == target_id)
    }

    /// The face that `shot` was shot on. `None` when the station does not
    /// know it: the stored score is then the only correct one.
    pub(super) fn of(&self, shot: &ShotView) -> Option<&Target> {
        if shot.target_id.is_empty() {
            return Some(&self.first);
        }
        self.of_id(&shot.target_id)
    }

    /// The face at the session time `t_us`: the target of the phase that
    /// started last at or before it.
    pub(super) fn at(
        &self,
        connection: &Connection,
        id: &str,
        t_us: i64,
    ) -> Result<&Target, String> {
        if self.later.is_empty() {
            return Ok(&self.first);
        }
        let target_id: Option<String> = connection
            .query_row(
                "SELECT target_id FROM phase WHERE session_id=?1 AND target_id IS NOT NULL
                    AND t_start_us<=?2 ORDER BY t_start_us DESC,\"index\" DESC LIMIT 1",
                rusqlite::params![id, t_us],
                |row| row.get(0),
            )
            .optional()
            .map_err(error)?;
        Ok(target_id
            .and_then(|target| self.of_id(&target))
            .unwrap_or(&self.first))
    }
}
